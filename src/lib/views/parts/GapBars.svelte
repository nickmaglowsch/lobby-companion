<script lang="ts">
  // Você contra o próximo elo: uma barra por métrica, com o zero no meio (para a direita é melhor) e
  // a margem de erro por cima. Cor só quando a diferença passa da variação normal entre partidas.
  import type { Gap } from "$lib/api";
  import { pts, t } from "$lib/i18n/index.svelte";
  import { statName, statValue } from "./profile";

  let { gaps }: { gaps: Gap[] } = $props();
  /** A barra inteira de um lado vale esta diferença (cresce se alguma passar). */
  const scale = $derived(Math.max(0.3, ...gaps.map((g) => Math.abs(g.diff) + g.error)));
  const side = (g: Gap) => g.diff * (g.lowerBetter ? -1 : 1);
  const at = (v: number) => 50 + Math.max(-1, Math.min(1, v / scale)) * 50;
  const perGame = ["deaths", "takedowns"];
  /** Abates e mortes por 30 minutos; o resto por minuto. */
  const value = (g: Gap, v: number) => statValue(g.id, perGame.includes(g.id) ? Math.round(v * 300) / 10 : v);
  const tip = (g: Gap) =>
    `${statName(g.id)}: ${value(g, g.mine)} × ${value(g, g.reference)} (±${Math.round(g.error * 200)}%)\n${t(g.sure ? "home.gapSure" : "home.gapNoise")}`;
</script>

<div class="gaps">
  {#each gaps as g (g.id)}
    {@const v = side(g)}
    <span class="nm" title={tip(g)}>{statName(g.id)}</span>
    <div class="bar" dir="ltr" title={tip(g)}>
      <i class="fill" class:up={g.sure && v > 0} class:down={g.sure && v < 0} style="left: {Math.min(50, at(v))}%; width: {Math.abs(at(v) - 50)}%"></i>
      <i class="err" style="left: {at(v - 2 * g.error)}%; width: {at(v + 2 * g.error) - at(v - 2 * g.error)}%"></i>
      <i class="zero"></i>
    </div>
    <span class="val" class:up={g.sure && v > 0} class:down={g.sure && v < 0} title={tip(g)}>{pts(g.diff * 100, 0)}%</span>
  {/each}
</div>

<style>
  .gaps { display: grid; grid-template-columns: auto minmax(60px, 1fr) auto; gap: 5px 8px; align-items: center; font-size: calc(12px * var(--fs)); }
  .nm { color: var(--muted); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; max-width: 110px; }
  .bar { position: relative; height: 12px; }
  .bar i { position: absolute; }
  .fill { top: 2px; height: 8px; background: var(--muted); opacity: 0.55; border-radius: 2px; }
  .fill.up { background: var(--good); opacity: 1; }
  .fill.down { background: var(--bad); opacity: 1; }
  .err { top: 5.5px; height: 1px; background: var(--text); opacity: 0.6; }
  .zero { left: 50%; top: 0; width: 1px; height: 12px; background: var(--muted); }
  .val { text-align: end; font-variant-numeric: tabular-nums; min-width: 38px; }
</style>
