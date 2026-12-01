<script lang="ts">
  // Os seus números em três cartões (combate, economia, mapa), cada um com um anel e barras, contra o
  // que se escolher em "contra": o próximo elo, o oponente de rota ou a sua média. Nada de nota: o
  // anel é a própria estatística e a marca é a comparação.
  import { championIcon, championSplash, type Review, type ReviewMetric } from "$lib/api";
  import { app } from "$lib/app.svelte";
  import { t } from "$lib/i18n/index.svelte";
  import Gauge from "./Gauge.svelte";
  import { against, statName, statValue, tierName, type Base } from "./profile";

  let { r, splash, format = "ring" }: { r: Review; splash: boolean; format?: string } = $props();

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

{#if base}
  <div class="versus">
    <span>{t("review.vs")}</span>
    <div class="seg" role="group">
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
      {#if splash}<i class="art" style="background-image: url({championSplash(r.champion)})"></i>{/if}
      <h2>{t(`review.group.${c.id}`)}</h2>
      {#if format === "ring"}
        <Gauge value={m.mine / scale(m, true)} mark={other(m) ? other(m)! / scale(m, true) : null} text={statValue(m.id, m.mine)} label={statName(m.id)} tone={tone(m)} />
      {:else}
        <div class="main"><b class={tone(m)}>{statValue(m.id, m.mine)}</b><span>{statName(m.id)}</span></div>
        {#if format === "bar"}<span class="track thick"><i class={tone(m)} style="width: {(m.mine / scale(m, true)) * 100}%"></i>{#if other(m)}<u style="inset-inline-start: {(other(m)! / scale(m, true)) * 100}%"></u>{/if}</span>{/if}
      {/if}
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
  .versus { display: flex; align-items: center; justify-content: center; gap: 8px; color: var(--muted); font-size: calc(12px * var(--fs)); }
  .versus::before, .versus::after { content: ""; flex: 1; height: 1px; background: linear-gradient(90deg, transparent, var(--line)); }
  .versus::after { background: linear-gradient(90deg, var(--line), transparent); }
  .seg { display: flex; gap: 2px; padding: 2px; background: var(--panel); border: 1px solid var(--line); border-radius: var(--r-md); }
  .seg button { display: flex; align-items: center; gap: 6px; border: none; background: none; color: var(--muted); padding: 2px 10px; border-radius: var(--r-sm); font-size: calc(12px * var(--fs)); }
  .seg button.on { background: var(--active); color: var(--text); }
  .seg img { width: 16px; height: 16px; border-radius: 50%; }
  .cards { display: grid; grid-template-columns: repeat(auto-fit, minmax(200px, 1fr)); gap: calc(10px * var(--gap)); }
  .card { position: relative; isolation: isolate; overflow: hidden; background: var(--panel); background-image: var(--panel-image); border: var(--bw) solid var(--card-border); border-radius: var(--r-md); box-shadow: var(--shadow); backdrop-filter: var(--backdrop); padding: 8px 14px 10px; min-width: 0; }
  /* A arte some antes das barras: o texto fica sempre sobre a cor do cartão. */
  .art { position: absolute; z-index: -1; inset: 0 0 auto; height: 160px; background: 50% 18% / cover no-repeat; opacity: 0.16; mask-image: linear-gradient(#000 20%, transparent); }
  @container style(--scheme: light) { .art { opacity: 0.1; } }
  h2 { margin: 0; text-align: center; font-size: calc(11px * var(--fs) * var(--hs)); color: var(--h-color); font-family: var(--font-head); text-transform: var(--h-case); font-weight: var(--h-weight); letter-spacing: var(--h-space); }
  .main { display: grid; justify-items: center; padding: 4px 0 2px; }
  .main b { font-size: calc(32px * var(--fs)); line-height: 1.15; font-variant-numeric: tabular-nums; }
  .main span { color: var(--muted); font-size: calc(11px * var(--fs)); }
  .cmp { margin: 2px 0 6px; text-align: center; font-size: calc(11px * var(--fs)); color: var(--muted); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .ring .cmp { margin-top: -8px; }
  .stat { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 3px 8px; align-items: baseline; padding-top: 5px; font-size: calc(12px * var(--fs)); font-variant-numeric: tabular-nums; }
  .nm { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .val { display: flex; gap: 6px; align-items: baseline; }
  small { color: var(--muted); font-size: calc(10px * var(--fs)); }
  small img { width: 11px; height: 11px; border-radius: 50%; vertical-align: -1px; margin-inline-end: 3px; }
  b.good { color: var(--good); }
  b.bad { color: var(--bad); }
  .track { grid-column: 1 / -1; position: relative; height: 5px; background: var(--panel-2); border-radius: 2px; box-shadow: inset 0 0 0 1px var(--line); }
  .track.thick { display: block; height: 10px; margin: 5px 0 3px; border-radius: var(--r-sm); }
  .track.thick i { border-radius: var(--r-sm); }
  .track i { position: absolute; inset-block: 0; inset-inline-start: 0; background: color-mix(in srgb, var(--text) 70%, var(--muted)); border-radius: 2px; }
  .track i.good { background: var(--good); }
  .track i.bad { background: var(--bad); }
  @media (max-width: 640px) { .card:last-child:nth-child(odd) { grid-column: 1 / -1; } }
  .track u { position: absolute; inset-block: -2px; width: 2px; margin-inline-start: -1px; background: var(--gold); }
</style>
