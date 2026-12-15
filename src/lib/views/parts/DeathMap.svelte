<script lang="ts">
  // As suas mortes no mapa: um desenho nosso do Summoner's Rift (rotas, rio e as duas bases nas cores
  // dos times), cada morte um ponto do tamanho do ouro que entregou. Clicar escolhe a morte.
  import type { ReviewDeath } from "$lib/types";
  import { t } from "$lib/i18n/index.svelte";
  import { at, deathKindName } from "./profile";
  import { deathTags, tagLabel } from "./focus";

  let { deaths, blue, selected, onpick }: { deaths: ReviewDeath[]; blue: boolean; selected: number | null; onpick: (t: number) => void } = $props();

  /** Lado do mapa (unidades do jogo); o azul embaixo à esquerda. */
  const SIDE = 14870;
  const px = (x: number) => (Math.min(Math.max(x, 0), SIDE) / SIDE) * 100;
  const most = $derived(Math.max(1, ...deaths.map((d) => d.loss.total)));
  const radius = (d: ReviewDeath) => 2.4 + 2.4 * Math.sqrt(d.loss.total / most);
  // A sua base embaixo à esquerda se você era do azul.
  /** Dica de um ponto: a hora, o tipo e a causa ("12:34 · emboscada · Do lado deles"). */
  const label = (d: ReviewDeath) => [at(d.t), deathKindName(d.kind), ...deathTags(d).map((x) => tagLabel(x, d.gold))].join(" · ");
  const [low, high] = $derived(blue ? ["var(--ally)", "var(--enemy)"] : ["var(--enemy)", "var(--ally)"]);
</script>

<svg viewBox="0 0 100 100" role="group" aria-label={t("review.deathMap")} data-ui="match-death-map">
  <rect class="ground" x="0.5" y="0.5" width="99" height="99" rx="6" />
  <path class="river" d="M 4 4 L 96 96" />
  <path class="lane" d="M 9 84 L 9 9 L 84 9 M 16 91 L 91 91 L 91 16 M 14 86 L 86 14" />
  <circle cx="9" cy="91" r="8" fill={low} class="base" />
  <circle cx="91" cy="9" r="8" fill={high} class="base" />
  {#each deaths as d (d.t)}
    {@const on = selected === d.t}
    <g
      role="button"
      tabindex="0"
      class="dot"
      class:on
      aria-label={label(d)}
      aria-pressed={on}
      onclick={() => onpick(d.t)}
      onkeydown={(e) => (e.key === "Enter" || e.key === " ") && (e.preventDefault(), onpick(d.t))}
    >
      <title>{label(d)}</title>
      <circle cx={px(d.x)} cy={100 - px(d.y)} r={radius(d)} />
    </g>
  {/each}
</svg>

<style>
  svg { display: block; width: 100%; height: auto; aspect-ratio: 1; }
  .ground { fill: color-mix(in srgb, var(--panel) 85%, var(--bg)); stroke: var(--line); stroke-width: 0.6; }
  .river { stroke: color-mix(in srgb, var(--ally) 16%, transparent); stroke-width: 7; stroke-linecap: round; fill: none; }
  .lane { stroke: color-mix(in srgb, var(--muted) 30%, transparent); stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; fill: none; }
  .base { opacity: 0.35; }
  .dot { cursor: pointer; outline: none; }
  .dot circle { fill: color-mix(in srgb, var(--bad) 75%, transparent); stroke: var(--bg); stroke-width: 0.8; transition: r 0.12s; }
  .dot:hover circle, .dot:focus-visible circle { fill: var(--bad); }
  .dot.on circle { fill: var(--bad); stroke: var(--text); stroke-width: 1.2; }
</style>
