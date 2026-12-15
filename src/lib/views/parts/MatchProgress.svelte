<script lang="ts">
  // Aba "Progresso" da análise: as metas do foco nesta partida, o que ela desbloqueou (medalhas e
  // recordes) e cada pilar contra a sua mediana. Só contra você mesmo.
  import { api } from "$lib/api";
  import type { GameProgress } from "$lib/types";
  import { app } from "$lib/app.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import Medal from "./Medal.svelte";
  import { achName, achText, better, goalText, medalName, metricName, pillarName, value, chime } from "./progress";

  let { id }: { id: number } = $props();
  // `undefined` = carregando; `null` = a partida não tem o que contar (sem a timeline).
  let g = $state<GameProgress | null | undefined>(undefined);
  let failed = $state<string | null>(null);
  $effect(() => {
    const want = id;
    g = undefined;
    failed = null;
    api.gameProgress(want).then((x) => { if (want === id) g = x; }).catch((e) => (failed = String(e)));
  });
  // Os degraus das medalhas vêm do progresso inteiro (a análise pode abrir antes da inicial).
  $effect(() => {
    if (!app.progress) app.loadProgress();
  });
  const steps = (id: string) => app.progress?.achievements.find((a) => a.id === id)?.steps;
</script>

{#if failed}
  <p class="small down">{failed}</p>
{:else if g === undefined}
  <p class="muted small">{t("review.loading")}</p>
{:else if g === null}
  <p class="muted small">{t("progress.gameNone")}</p>
{:else}
  <div class="wrap" data-ui="match-progress">
    {#if g.goals.length}
    <section>
      <h2>{t("progress.gameGoals")}{#if g.streak}<span class="muted small">{t("progress.streakNow", { n: g.streak })}</span>{/if}</h2>
      <div class="goals">
        {#each g.goals as x (x.pillar)}
          <div class="lc-card goal" class:hit={x.hit}>
            <span class="lc-label">{pillarName(x.pillar)}</span>
            <div class="line">
              <b class={x.hit ? "up" : "down"}>{x.hit ? "✓" : "✗"} {value(x.metric, x.value)}</b>
              {#if x.raised}<span class="chip">{t("progress.raised")} ▲</span>{/if}
            </div>
            <span class="muted small" title={goalText(x.metric, x.target, x.lowerBetter)}>{goalText(x.metric, x.target, x.lowerBetter)}</span>
          </div>
        {/each}
      </div>
    </section>
    {/if}

    <section>
      <h2>{t("progress.gameNew")}</h2>
      {#if g.unlocked.length || g.records.length}
        <div class="new">
          {#each g.unlocked as u (u.id)}
            {@const s = steps(u.id)}
            <button class="lc-card unlock" title={t("settings.overlayTest")} onclick={() => chime(app.settings?.overlay.volume ?? 30, u.medal)}>
              <Medal medal={u.medal} size={36} glow />
              <span class="txt"><b>{achName(u.id)}</b><span class="muted small">{medalName(u.medal)}{#if s} · {achText(u.id, s[u.medal - 1])}{/if}</span></span>
            </button>
          {/each}
          {#each g.records as r (r.id)}
            <div class="lc-card unlock">
              <span class="star" aria-hidden="true">★</span>
              <span class="txt"><b title={metricName(r.id)}>{metricName(r.id)}</b><span class="muted small">{t("progress.newRecord")} · {value(r.id, r.value)}{#if r.before !== null} · {t("progress.recordBefore", { value: value(r.id, r.before) })}{/if}</span></span>
            </div>
          {/each}
        </div>
      {:else}<p class="muted small">{t("progress.gameNothing")}</p>{/if}
    </section>

    <section>
      <h2 title={t("progress.gamePillarsTip")}>{t("progress.gamePillars")}</h2>
      <div class="lc-card pillars">
        {#each g.pillars as p (p.id)}
          {@const up = better(p.value, p.median, p.lowerBetter, p.step)}
          <div class="pillar">
            <span class="name"><b>{pillarName(p.id)}</b><span class="muted" title={metricName(p.metric)}>{metricName(p.metric)}</span></span>
            <b class="n" class:up={up === true} class:down={up === false}>{up === null ? "" : p.value > p.median ? "▲ " : "▼ "}{value(p.metric, p.value)}</b>
            <span class="muted small med">{t("progress.median", { value: value(p.metric, p.median) })}</span>
          </div>
        {/each}
      </div>
    </section>
  </div>
{/if}

<style>
  .wrap { display: grid; gap: calc(12px * var(--gap)); }
  h2 { margin: 0 0 6px; font-size: calc(var(--t-sm) * var(--hs)); color: var(--h-color); font-family: var(--font-head); text-transform: var(--h-case); font-weight: var(--h-weight); letter-spacing: var(--h-space); display: flex; gap: 8px; align-items: baseline; }
  h2 .small { text-transform: none; letter-spacing: 0; font-weight: normal; font-family: var(--font); }
  .small { font-size: var(--t-xs); }
  .goals { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: calc(8px * var(--gap)); }
  .goal { --c: var(--bad); display: grid; gap: 2px; padding: 10px 12px; min-width: 0; background-image: linear-gradient(90deg, color-mix(in srgb, var(--c) 12%, transparent), transparent 70%), var(--panel-image); border-inline-start: 3px solid var(--c); }
  .goal.hit { --c: var(--good); }
  .goal .line { display: flex; align-items: baseline; gap: 8px; }
  .goal b { font-size: var(--t-xl); line-height: 1.2; }
  .goal .small { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .chip { font-size: var(--t-2xs); font-weight: 600; color: var(--gold); border: 1px solid var(--gold-dim); border-radius: var(--r-pill); padding: 0 6px; white-space: nowrap; }
  .new { display: grid; grid-template-columns: repeat(auto-fill, minmax(240px, 1fr)); gap: calc(8px * var(--gap)); }
  .unlock { display: flex; align-items: center; gap: 10px; padding: 8px 12px; text-align: start; min-width: 0; color: var(--text); font: inherit; }
  button.unlock:hover { border-color: var(--gold); }
  .txt { display: grid; min-width: 0; }
  .txt b { font-size: var(--t-sm); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .txt .small { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .star { width: 36px; text-align: center; font-size: var(--t-2xl); color: var(--gold); text-shadow: 0 0 10px color-mix(in srgb, var(--gold) 50%, transparent); }
  .pillars { padding: 4px 12px; display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); column-gap: 20px; }
  .pillar { display: grid; grid-template-columns: minmax(0, 1fr) auto; grid-template-rows: auto auto; column-gap: 8px; padding: 6px 0; border-top: 1px solid var(--line); }
  .pillar:nth-child(-n + 2) { border-top: none; }
  .name { display: grid; min-width: 0; grid-row: span 2; }
  .name b { font-size: var(--t-sm); font-weight: 600; }
  .name > span { font-size: var(--t-2xs); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .n { justify-self: end; font-size: var(--t-base); white-space: nowrap; }
  .med { justify-self: end; font-size: var(--t-2xs); white-space: nowrap; }
  @media (max-width: 640px) { .goals, .pillars { grid-template-columns: minmax(0, 1fr); } .pillar:nth-child(2) { border-top: 1px solid var(--line); } }
</style>
