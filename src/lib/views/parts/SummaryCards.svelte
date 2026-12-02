<script lang="ts">
  // Os seus números em três cartões (combate, economia, mapa), cada um com um anel e barras, contra o
  // que se escolher em "contra": o próximo elo, o oponente de rota ou a sua média. Nada de nota: o
  // anel é a própria estatística e a marca é a comparação.
  import { championIcon, championSplash, type Review, type ReviewMetric } from "$lib/api";
  import { app } from "$lib/app.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import Gauge from "./Gauge.svelte";
  import { against, statName, statValue, tierName, type Base } from "./profile";


  /** `art` = fundo da economia e do mapa (`match.cardArt` do tema): o combate tem a arte do campeão. */
  let { r, splash, format = "ring", art = "icons" }: { r: Review; splash: boolean; format?: string; art?: string } = $props();

  const bases = $derived<Base[]>([
    ...(r.reference ? ["reference" as Base] : []),
    ...(r.opponent ? ["opponent" as Base] : []),
    ...(r.usualGames ? ["usual" as Base] : []),
  ]);
  let picked = $state<Base | null>(null);
  const base = $derived<Base | null>(picked && bases.includes(picked) ? picked : (bases[0] ?? null));
  const baseName = (b: Base) => (b === "reference" ? tierName(r.reference!.tier) : b === "opponent" ? app.champName(r.opponent) : t("review.usual"));

  /** Uma barra: a métrica, o nome e como escrever o número. */
  interface Bar { m: ReviewMetric; name: string }
  const metric = (id: string) => r.metrics.find((m) => m.id === id);
  const bar = (id: string): Bar[] => {
    const m = metric(id);
    return m ? [{ m, name: statName(id) }] : [];
  };
  const me = $derived(r.rows.find((x) => x.me));
  const foe = $derived(r.rows.find((x) => !x.ally && x.lane && x.lane === me?.lane));
  // CS de cada parte da partida, dos quadros de cada minuto: só o oponente tem com o que comparar.
  const phases = $derived.by((): Bar[] => {
    if (!r.rift || !metric("cs") || !me?.series.cs.length) return [];
    const at = (list: number[] | undefined, minute: number) => list?.[Math.min(minute, list.length - 1)] ?? 0;
    const end = me.series.cs.length - 1;
    const parts = ([[0, 10, "0–10′"], [10, 20, "10–20′"], [20, end, "20′+"]] as const).filter(([a, b]) => end > a && b > a);
    return parts.map(([a, b, label]) => ({
      name: `${t("stat.csTotal")} ${label}`,
      m: { id: `cs${a}`, mine: at(me.series.cs, b) - at(me.series.cs, a), reference: null, opponent: foe ? at(foe.series.cs, b) - at(foe.series.cs, a) : null, usual: null, lowerBetter: false, verdict: null },
    }));
  });
  // No ARAM não há visão: o dano do time vai para o combate e sobram dois cartões.
  const cards = $derived(
    [
      { id: "combat", ring: metric("kp"), bars: [...bar("takedowns"), ...bar("damage"), ...bar("deaths"), ...(metric("vision") ? [] : bar("damageShare"))] },
      { id: "farm", ring: metric("cs") ?? metric("gold"), bars: [...phases, ...(metric("cs") ? bar("gold") : [])] },
      { id: "map", ring: metric("vision"), bars: [...bar("objectives"), ...bar("turrets"), ...bar("damageShare")] },
    ].filter((c) => c.ring),
  );
  /** Fim da escala: um pouco além do maior valor conhecido (porcentagens vão até 100). */
  const scale = (m: ReviewMetric, ring = false) => (ring && m.id === "kp" ? 1 : Math.max(m.mine, m.reference ?? 0, m.opponent ?? 0, m.usual ?? 0, 1e-9) * 1.15);
  // Nem tudo existe em toda comparação (o lolalytics não tem visão nem dano a torres): sem o dado
  // dela, vale o oponente e, por último, a sua média. O nome ou o ícone do lado diz qual foi.
  const used = (m: ReviewMetric): Base | null => [base, "opponent" as Base, "usual" as Base].find((b): b is Base => !!b && m[b] !== null) ?? null;
  const other = (m: ReviewMetric) => {
    const b = used(m);
    return b && m[b];
  };
  const tone = (m: ReviewMetric) => {
    const b = used(m);
    return b ? against(m, b) : "even";
  };
  const gap = (m: ReviewMetric) => {
    const o = other(m);
    return o && o > 0 ? Math.round((m.mine / o - 1) * 100) : null;
  };
  const sign = (n: number) => `${n > 0 ? "+" : n < 0 ? "−" : ""}${Math.abs(n)}%`;
</script>

<!-- Pilha de `n` moedas com o centro em `cx` e a base em `bottom` (coordenadas do desenho, 64 × 64). -->
{#snippet coins(cx: number, bottom: number, n: number)}
  {@const top = bottom - n * 6}
  <path d="M{cx - 10} {top}V{bottom}A10 3.6 0 0 0 {cx + 10} {bottom}V{top}" />
  {#each { length: n - 1 } as _, i (i)}<path class="line" d="M{cx - 10} {bottom - (i + 1) * 6}A10 3.6 0 0 0 {cx + 10} {bottom - (i + 1) * 6}" />{/each}
  <ellipse cx={cx} cy={top} rx="10" ry="3.6" />
  <ellipse class="line" cx={cx} cy={top} rx="5.6" ry="1.9" />
{/snippet}

{#if base}
  <div class="versus">
    <span>{t("review.vs")}</span>
    <div class="seg lc-seg" role="group">
      {#each bases as b (b)}
        <button class:on={b === base} aria-pressed={b === base} title={b === "opponent" ? t("review.opponent") : b === "usual" ? t("review.usualTip", { n: r.usualGames }) : undefined} onclick={() => (picked = b)}>
          {#if b === "opponent"}<img src={championIcon(r.opponent)} alt="" />{/if}{baseName(b)}
        </button>
      {/each}
    </div>
  </div>
{/if}
<div class="cards">
  {#each cards as c (c.id)}
    {@const m = c.ring!}
    {@const d = gap(m)}
    <section class="card {format}" data-ui="match-card">
      {#if c.id === "combat" || art === "splash"}
        {#if splash}<i class="art" style="background-image: url({championSplash(r.champion)})"></i>{/if}
      {:else if art === "icons" || art === "glow"}
        <!-- Cor do assunto (ouro, time) e, em "icons", um desenho nosso de moedas ou ward. -->
        <i class="glow {c.id}" class:only={art === "glow"}></i>
        {#if art === "icons"}
          <svg class="mark {c.id}" viewBox="0 0 64 64" aria-hidden="true">
            {#if c.id === "farm"}
              <!-- Três pilhas de moedas (a do meio atrás), como o ícone de ouro do jogo. -->
              {@render coins(32, 49, 5)}{@render coins(17, 58, 3)}{@render coins(47, 58, 4)}
            {:else}
              <!-- Ward: gema lapidada em cima, duas asas abertas para cima e o cabo afinando até a base. -->
              <path d="M28 35 L5 14 L8 29 L14 38 L21 44 L28 43Z" />
              <path class="line" d="M27 38L10 22 M19 31L14 37 M14 26L9 29 M23 35L21 41" />
              <path d="M36 35 L59 14 L56 29 L50 38 L43 44 L36 43Z" />
              <path class="line" d="M37 38L54 22 M45 31L50 37 M50 26L55 29 M41 35L43 41" />
              <path d="M28 32h8l-.8 12 4 14H24.8l4-14Z" />
              <path class="line" d="M28.7 37l6.6-2.4M28.4 43l7.2-2.6M27 50l9.6-3.4" />
              <path d="M25 27h14l-2.5 5h-9Z" />
              <path d="M19 17 24 8l8-3 8 3 5 9-13 10Z" />
              <path class="line" d="M19 17h26M24 8l4 9 4 10 4-10 4-9M32 5l-4 12M32 5l4 12" />
            {/if}
          </svg>
        {/if}
      {/if}
      <!-- Como no Blitz: o número em destaque, o nome do grupo grande embaixo e a comparação apagada. -->
      {#if format === "ring"}
        <Gauge value={m.mine / scale(m, true)} mark={other(m) ? other(m)! / scale(m, true) : null} text={statValue(m.id, m.mine)} label={statName(m.id)} tone={tone(m)} />
      {:else}
        <div class="main"><b class={tone(m)}>{statValue(m.id, m.mine)}</b><span>{statName(m.id)}</span></div>
        {#if format === "bar"}<span class="track thick"><i class={tone(m)} style="width: {(m.mine / scale(m, true)) * 100}%"></i>{#if other(m)}<u style="inset-inline-start: {(other(m)! / scale(m, true)) * 100}%"></u>{/if}</span>{/if}
      {/if}
      <h2>{t(`review.group.${c.id}`)}</h2>
      <p class="cmp">{#if d !== null}<b class={tone(m)} dir="ltr">{sign(d)}</b> {baseName(used(m)!)} <span dir="ltr">({statValue(m.id, other(m)!)})</span>{:else}&nbsp;{/if}</p>
      {#each c.bars as b (b.m.id)}
        {@const o = other(b.m)}
        <div class="stat" title={o !== null ? `${baseName(used(b.m)!)}: ${statValue(b.m.id, o)}` : undefined}>
          <span class="nm">{b.name}</span>
          <span class="val">{#if o !== null}<small>{#if used(b.m) === "opponent" && base !== "opponent"}<img src={championIcon(r.opponent)} alt={app.champName(r.opponent)} />{/if}{statValue(b.m.id, o)}</small>{/if}<b class={tone(b.m)}>{statValue(b.m.id, b.m.mine)}</b></span>
          <span class="track"><i class={tone(b.m)} style="width: {(b.m.mine / scale(b.m)) * 100}%"></i>{#if o}<u style="inset-inline-start: {(o / scale(b.m)) * 100}%"></u>{/if}</span>
        </div>
      {/each}
    </section>
  {/each}
</div>

<style>
  .versus { display: flex; align-items: center; justify-content: center; gap: 8px; color: var(--muted); font-size: var(--t-sm); }
  .versus::before, .versus::after { content: ""; flex: 1; height: 1px; background: linear-gradient(90deg, transparent, var(--line)); }
  .versus::after { background: linear-gradient(90deg, var(--line), transparent); }
  .seg button { display: flex; align-items: center; gap: 6px; font-size: var(--t-sm); }
  .seg img { width: 16px; height: 16px; border-radius: 50%; }
  .cards { display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: calc(10px * var(--gap)); }
  /* Cartão translúcido com a arte do campeão no fundo, sumindo para baixo; brilho fino na borda de cima. */
  .card { position: relative; isolation: isolate; overflow: hidden; display: flex; flex-direction: column; background: color-mix(in srgb, var(--panel) 88%, transparent); background-image: linear-gradient(180deg, color-mix(in srgb, var(--text) 4%, transparent), transparent 40%), var(--panel-image); border: var(--bw) solid var(--card-border); border-radius: var(--r-md); box-shadow: inset 0 1px 0 color-mix(in srgb, var(--text) 7%, transparent), var(--shadow); backdrop-filter: var(--backdrop); padding: 16px 16px 14px; min-width: 0; }
  /* A arte some antes das barras: o texto fica sempre sobre a cor do cartão. */
  .art { position: absolute; z-index: -1; inset: 0; background: 50% 18% / cover no-repeat; opacity: 0.3; mask-image: linear-gradient(180deg, #000 0%, rgb(0 0 0 / 0.55) 35%, transparent 72%); }
  @container style(--scheme: light) { .art { opacity: 0.14; } }
  /* Brilho da cor do assunto (ouro na economia, time na visão) e um desenho nosso grande no canto. */
  .glow { --g: var(--card-gold); position: absolute; z-index: -1; inset: 0; background: radial-gradient(120% 70% at 50% -10%, color-mix(in srgb, var(--g) 16%, transparent), transparent 65%); }
  .glow.map { --g: var(--ally); }
  .glow.only { background: radial-gradient(120% 75% at 50% -10%, color-mix(in srgb, var(--g) 26%, transparent), transparent 70%), radial-gradient(60% 40% at 100% 100%, color-mix(in srgb, var(--g) 10%, transparent), transparent); }
  /* Silhueta quase opaca (o que está atrás some, como numa pilha de verdade), traço na cor do assunto. */
  .mark { --g: var(--card-gold); position: absolute; z-index: -1; top: 36px; inset-inline-end: -44px; width: 164px; height: 164px; fill: color-mix(in srgb, var(--g) 9%, var(--panel)); stroke: color-mix(in srgb, var(--g) 34%, transparent); stroke-width: 1.3; stroke-linecap: round; stroke-linejoin: round; opacity: 0.9; mask-image: linear-gradient(180deg, #000 35%, transparent 96%); }
  .mark .line { fill: none; stroke: color-mix(in srgb, var(--g) 22%, transparent); }
  .mark.map { --g: var(--ally); }
  h2 { margin: 6px 0 0; text-align: center; font-size: calc(var(--t-lg) * var(--hs)); color: var(--h-color); font-family: var(--font-head); text-transform: var(--h-case); font-weight: var(--h-weight); letter-spacing: var(--h-space); }
  .ring h2 { margin-top: -4px; }
  .main { display: grid; justify-items: center; padding: 6px 0 2px; }
  .main b { font-size: var(--t-3xl); font-weight: 700; line-height: 1.15; font-variant-numeric: tabular-nums; }
  .main span { color: var(--muted); font-size: var(--t-xs); }
  .cmp { margin: 2px 0 10px; text-align: center; font-size: var(--t-xs); color: var(--muted); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .stat { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 6px 8px; align-items: baseline; padding-top: 10px; font-size: var(--t-sm); font-variant-numeric: tabular-nums; }
  .nm { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-weight: 500; }
  .val { display: flex; gap: 6px; align-items: baseline; }
  .val b { font-weight: 700; }
  small { color: var(--muted); font-size: var(--t-2xs); }
  small img { width: 11px; height: 11px; border-radius: 50%; vertical-align: -1px; margin-inline-end: 4px; }
  b.good { color: var(--good); }
  b.bad { color: var(--bad); }
  /* Barra: trilho translúcido, preenchimento em degradê com brilho, a comparação como um traço fino. */
  .track { grid-column: 1 / -1; position: relative; height: 6px; background: color-mix(in srgb, var(--text) 9%, transparent); border-radius: 999px; }
  .track.thick { display: block; height: 10px; margin: 8px 0 4px; }
  .track i { --c: color-mix(in srgb, var(--text) 72%, var(--muted)); position: absolute; inset-block: 0; inset-inline-start: 0; max-width: 100%; border-radius: inherit; background: linear-gradient(90deg, color-mix(in srgb, var(--c) 55%, transparent), var(--c)); box-shadow: 0 0 8px color-mix(in srgb, var(--c) 35%, transparent); }
  .track i:dir(rtl) { background: linear-gradient(270deg, color-mix(in srgb, var(--c) 55%, transparent), var(--c)); }
  .track i.good { --c: var(--good); }
  .track i.bad { --c: var(--bad); }
  .track u { position: absolute; inset-block: -3px; width: 2px; margin-inline-start: -1px; border-radius: 2px; background: var(--gold); box-shadow: 0 0 0 1px color-mix(in srgb, var(--panel) 70%, transparent); }
  @media (max-width: 640px) { .card:last-child:nth-child(odd) { grid-column: 1 / -1; } }
</style>
