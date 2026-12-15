<script lang="ts">
  // Uma meta do foco: o número a bater, as 5 últimas tentativas e quanto falta para ela subir.
  import type { Goal } from "$lib/types";
  import { laneName, t } from "$lib/i18n/index.svelte";
  import { goalText, metricName, pillarName, value } from "./progress";

  let { goal, compact = false }: { goal: Goal; compact?: boolean } = $props();
  const RAISE = 3;
  const last = $derived(goal.tries.slice(-5));
  const hits = $derived(last.filter((x) => x.hit).length);
  const slots = $derived([...last, ...Array.from({ length: 5 - last.length }, () => null)]);
</script>

<div class="goal" class:compact data-ui="progress-goal">
  <div class="top">
    <span class="lc-label">{pillarName(goal.pillar)}{#if goal.lane}{" · "}{laneName(goal.lane)}{/if}</span>
    {#if goal.suggested}<span class="pill" title={t("progress.suggestedTip")}>{t("progress.suggested")}</span>{/if}
    {#if !compact}<span class="muted small start">{t("progress.start", { value: value(goal.metric, goal.start) })}</span>{/if}
  </div>
  <!-- O nome encolhe com reticências; o número a bater nunca some (nome longo cortava o "≥ +600" em 720 px). -->
  <b class="text" title={goalText(goal.metric, goal.target, goal.lowerBetter)}><span class="name">{metricName(goal.metric)}</span> <span class="aim">{goal.lowerBetter ? "≤" : "≥"} {value(goal.metric, goal.target)}</span></b>
  <div class="tries" role="list" aria-label={t("progress.tries", { hit: hits, n: last.length })}>
    {#each slots as x, i (i)}
      {#if x}
        <span class="try" class:hit={x.hit} role="listitem" title="{value(goal.metric, x.value)} · {t(x.hit ? 'progress.goalHit' : 'progress.goalMissed')}">
          <i>{x.hit ? "✓" : "✗"}</i>{#if !compact}<small>{value(goal.metric, x.value)}</small>{/if}
        </span>
      {:else}
        <span class="try empty" role="listitem"><i></i>{#if !compact}<small>&nbsp;</small>{/if}</span>
      {/if}
    {/each}
  </div>
  <span class="muted small foot">
    {#if !last.length}{t("progress.noTries")}
    {:else}{t("progress.tries", { hit: hits, n: last.length })} · {hits >= RAISE ? t("progress.raiseNow") : t("progress.raise", { n: RAISE - hits })}{/if}
  </span>
</div>

<style>
  .goal { display: grid; gap: 6px; min-width: 0; }
  .top { display: flex; align-items: center; gap: 6px; min-width: 0; }
  .start { margin-inline-start: auto; white-space: nowrap; }
  .pill { font-size: var(--t-2xs); font-weight: 600; padding: 0 6px; border-radius: var(--r-pill); color: var(--gold); border: 1px solid var(--gold-dim); white-space: nowrap; }
  .text { display: flex; gap: 0.3em; min-width: 0; font-size: var(--t-lg); line-height: 1.2; white-space: nowrap; }
  .name { min-width: 0; overflow: hidden; text-overflow: ellipsis; }
  .aim { flex: none; }
  .compact .text { font-size: var(--t-base); }
  .tries { display: grid; grid-template-columns: repeat(5, minmax(0, 1fr)); gap: 6px; }
  .try { display: grid; justify-items: center; gap: 2px; }
  .try i { width: 100%; height: 22px; display: grid; place-items: center; border-radius: var(--r-sm); font-style: normal; font-size: var(--t-xs); font-weight: 700; color: var(--bad);
    background: color-mix(in srgb, var(--bad) 14%, transparent); border: 1px solid color-mix(in srgb, var(--bad) 40%, transparent); }
  .try.hit i { color: var(--good); background: linear-gradient(180deg, color-mix(in srgb, var(--good) 34%, transparent), color-mix(in srgb, var(--good) 14%, transparent));
    border-color: color-mix(in srgb, var(--good) 60%, transparent); box-shadow: 0 0 8px color-mix(in srgb, var(--good) 25%, transparent); }
  .try.empty i { background: none; border: 1px dashed var(--line); }
  .compact .try i { height: 14px; font-size: var(--t-2xs); }
  .try small { font-size: var(--t-2xs); color: var(--muted); }
  .small { font-size: var(--t-xs); }
  .foot { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
</style>
