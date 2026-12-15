<script lang="ts">
  // Os seus números em três cartões (combate, economia, mapa), cada um com um anel e barras, contra o
  // que se escolher em "contra": um elo (lolalytics, à escolha), o oponente de rota ou a sua média.
  // Clicar na economia ou no combate mostra embaixo o gráfico minuto a minuto (CS ou ouro) contra a
  // mesma comparação, com um texto montado por regra. Nada de nota: o anel é a própria estatística e
  // a marca é a comparação.
  import { championIcon, championSplash } from "$lib/icons";
  import { RANK_IDS } from "$lib/options";
  import type { Review, ReviewMetric } from "$lib/types";
  import { app } from "$lib/app.svelte";
  import { i18n, num, pct, t } from "$lib/i18n/index.svelte";
  import Gauge from "./Gauge.svelte";
  import LineChart from "./LineChart.svelte";
  import { against, expected, statName, statValue, tierName, type Base } from "./profile";

  /** `art` = fundo da economia e do mapa (`match.cardArt` do tema): o combate tem a arte do campeão. */
  let { r, splash, format = "ring", art = "icons" }: { r: Review; splash: boolean; format?: string; art?: string } = $props();
  type Tone = "good" | "even" | "bad";

  const bases = $derived<Base[]>([
    ...(r.reference ? ["reference" as Base] : []),
    ...(r.opponent ? ["opponent" as Base] : []),
    ...(r.usualGames ? ["usual" as Base] : []),
  ]);
  let picked = $state<Base | null>(null);
  const base = $derived<Base | null>(picked && bases.includes(picked) ? picked : (bases[0] ?? null));
  const baseName = (b: Base) => (b === "reference" ? tierName(r.reference!.tier) : b === "opponent" ? app.champName(r.opponent) : t("review.usual"));

  // O elo na caixa: o pedido; sem pedido, o que veio ("master_plus" quando faltou gente no alvo).
  const ref = $derived(r.reference);
  const avg = $derived(ref?.averages);
  const shownTier = $derived(app.reviewTier ?? (ref ? (RANK_IDS.includes(ref.tier) ? ref.tier : "master") : null));
  const tierColor = $derived(`var(--rank-${(shownTier ?? "silver").replace("_plus", "")})`);
  let tierWidth = $state(0);
  function chooseTier(e: Event) {
    picked = "reference";
    app.setReviewTier((e.currentTarget as HTMLSelectElement).value);
  }

  /** Uma barra: a métrica, o nome e como escrever o número. */
  interface Bar { m: ReviewMetric; name: string }
  const metric = (id: string) => r.metrics.find((m) => m.id === id);
  const bar = (id: string): Bar[] => {
    const m = metric(id);
    return m ? [{ m, name: statName(id) }] : [];
  };
  const me = $derived(r.rows.find((x) => x.me));
  const foe = $derived(r.rows.find((x) => !x.ally && x.lane && x.lane === me?.lane));

  // ----- minuto a minuto -----
  const xs = $derived(r.points.map((p) => p.t / 60000));
  const end = $derived(xs.at(-1) ?? 0);
  /** Valor da série em `m` minutos (interpolado entre os quadros de cada minuto). */
  function at(ys: number[], m: number): number {
    if (!ys.length) return 0;
    if (m <= xs[0]) return ys[0];
    for (let i = 1; i < xs.length && i < ys.length; i++) {
      if (xs[i] >= m) return ys[i - 1] + ((m - xs[i - 1]) / (xs[i] - xs[i - 1] || 1)) * (ys[i] - ys[i - 1]);
    }
    return ys[Math.min(ys.length, xs.length) - 1];
  }

  // CS da média do elo em `m` minutos: a curva da rota que vem pronta do Rust (a regra por duração
  // de `expected` só vale para a partida inteira e dava CS demais no começo); sem ela, a regra.
  const refCs = $derived(r.points.every((p) => p.referenceCs !== null) ? r.points.map((p) => p.referenceCs!) : null);
  const avgCs = (m: number) => (refCs ? at(refCs, m) : avg ? expected(avg, "cs", m) : 0);

  // CS de cada fase: a média do elo pela curva da rota e o oponente pelos quadros dele.
  const PHASES = [["lane", 0, 14], ["mid", 14, 25], ["late", 25, Infinity]] as const;
  type Phase = (typeof PHASES)[number][0];
  interface PhaseBar extends Bar { phase: Phase; from: number; to: number }
  const phases = $derived.by((): PhaseBar[] => {
    if (!r.rift || !metric("cs") || !me?.series.cs.length) return [];
    return PHASES.filter(([, a]) => end > a + 1).map(([phase, a, b]) => {
      const to = Math.min(b, end);
      return {
        phase, from: a, to, name: t(`perf.phase.${phase}`),
        m: {
          id: `cs${a}`, mine: at(me.series.cs, to) - at(me.series.cs, a), lowerBetter: false, verdict: null, usual: null,
          reference: avg ? avgCs(to) - avgCs(a) : null,
          opponent: foe?.series.cs.length ? at(foe.series.cs, to) - at(foe.series.cs, a) : null,
        },
      };
    });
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
  const tone = (m: ReviewMetric): Tone => {
    const b = used(m);
    return b ? against(m, b) : "even";
  };
  const gap = (m: ReviewMetric) => {
    const o = other(m);
    return o && o > 0 ? Math.round((m.mine / o - 1) * 100) : null;
  };
  const sign = (n: number) => `${n > 0 ? "+" : n < 0 ? "−" : ""}${Math.abs(n)}%`;

  // ----- o gráfico do cartão escolhido -----
  // Só a economia (CS) e o combate (ouro: o cliente não dá o dano minuto a minuto) têm curva.
  type Cat = "farm" | "combat";
  const cats = $derived<Cat[]>(xs.length > 1 && me && r.rift ? cards.map((c) => c.id).filter((id): id is Cat => (id === "farm" && !!metric("cs")) || id === "combat") : []);
  let chosen = $state<Cat>("farm");
  const cat = $derived<Cat | null>(cats.includes(chosen) ? chosen : (cats[0] ?? null));
  const stat = $derived(cat === "combat" ? ("gold" as const) : ("cs" as const));
  // A curva de comparação: a do oponente se ele foi escolhido; senão a média do elo; sem ela, o oponente.
  const lineBase = $derived<"reference" | "opponent" | null>(
    base === "opponent" && foe ? "opponent" : avg ? "reference" : foe ? "opponent" : null,
  );
  const lineName = $derived(lineBase === "reference" ? t("perf.avg", { tier: tierName(ref!.tier) }) : lineBase === "opponent" ? app.champName(r.opponent) : "");
  const lineColor = $derived(lineBase === "opponent" ? "var(--enemy)" : tierColor);
  const mine = $derived(me && cat ? me.series[stat] : []);
  const theirs = $derived(
    lineBase === "reference" && avg ? xs.map((m) => (stat === "cs" ? avgCs(m) : expected(avg, stat, m))) : lineBase === "opponent" && foe ? foe.series[stat] : [],
  );
  const points = $derived(mine.slice(0, xs.length).map((y, i) => ({ x: xs[i], y })));
  const refPoints = $derived(theirs.slice(0, points.length).map((y, i) => ({ x: xs[i], y })));
  const top = $derived(Math.max(1, ...points.map((p) => p.y), ...refPoints.map((p) => p.y)));
  const step = $derived([25, 50, 100, 250, 500, 1000, 2500, 5000, 10000].find((s) => top / s <= 5) ?? 20000);
  const ceil = $derived(Math.ceil((top * 1.04) / step) * step);
  const ticks = $derived(Array.from({ length: Math.round(ceil / step) + 1 }, (_, i) => ({ y: i * step, label: stat === "gold" && i ? `${(i * step) / 1000}k` : num(i * step) })));
  const xTicks = $derived.by(() => {
    const out = [{ x: 0, label: "0" }];
    for (let m = 5; m < end - 1; m += 5) out.push({ x: m, label: `${m}` });
    return out;
  });
  const phaseTone = (p: PhaseBar): Tone => (lineBase ? against(p.m, lineBase) : "even");
  const bands = $derived(cat === "farm" ? phases.filter((p) => phaseTone(p) !== "even").map((p) => ({ from: p.from, to: p.to, good: phaseTone(p) === "good" })) : []);
  const tip = (i: number) =>
    `${Math.round(xs[i])} min · ${t("perf.you")} ${num(Math.round(points[i].y))}${refPoints[i] ? ` · ${lineName} ${num(Math.round(refPoints[i].y))}` : ""}`;

  // ----- o texto (só contra a média do elo: as frases falam da média) -----
  /** Partes de uma frase traduzida, com os números marcados para destacar. */
  interface Part { text: string; hl: boolean }
  function rich(key: string, params: Record<string, string | number> = {}): Part[] {
    const marked = Object.fromEntries(Object.entries(params).map(([k, v]) => [k, k === "tier" || k === "list" ? String(v) : `\u0002${v}\u0003`]));
    return t(key, marked).split(/(\u0002[^\u0003]*\u0003)/).filter(Boolean).map((s) => (s.startsWith("\u0002") ? { text: s.slice(1, -1), hl: true } : { text: s, hl: false }));
  }
  const list = (ids: Phase[]) => new Intl.ListFormat(i18n.tag, { type: "conjunction" }).format(ids.map((id) => t(`perf.phase.${id}`)));
  const headline = $derived.by((): Part[][] => {
    if (!avg || lineBase !== "reference" || !cat) return [];
    const tier = tierName(ref!.tier);
    const out: Part[][] = [];
    if (cat === "farm") {
      const tones = phases.map((p) => ({ id: p.phase, tone: phaseTone(p) }));
      const good = tones.filter((p) => p.tone === "good").map((p) => p.id);
      const bad = tones.filter((p) => p.tone === "bad").map((p) => p.id);
      const cs = metric("cs");
      const total = cs ? against(cs, "reference") : "even";
      if (tones.length && good.length === tones.length) out.push(rich("perf.farm.allGood", { tier }));
      else if (tones.length && bad.length === tones.length) out.push(rich("perf.farm.allBad", { tier }));
      else {
        if (good.length) out.push(rich("perf.farm.above", { list: list(good) }));
        if (bad.length) out.push(rich("perf.farm.below", { list: list(bad) }));
        // Nenhuma fase passou do corte, mas o total pode passar (o anel): o texto segue o anel.
        if (!good.length && !bad.length) out.push(rich(total === "good" ? "perf.farm.totalGood" : total === "bad" ? "perf.farm.totalBad" : "perf.farm.even", { tier }));
      }
      // A maior diferença para a média, na direção que mais pesou.
      const diffs = points.map((p, i) => p.y - (refPoints[i]?.y ?? 0));
      const hi = diffs.indexOf(Math.max(...diffs));
      const lo = diffs.indexOf(Math.min(...diffs));
      const ahead = diffs[hi] ?? 0;
      const behind = -(diffs[lo] ?? 0);
      if (ahead >= 8 && ahead >= behind) out.push(rich("perf.farm.ahead", { min: Math.round(xs[hi]), n: Math.round(ahead) }));
      else if (behind >= 8) out.push(rich("perf.farm.behind", { min: Math.round(xs[lo]), n: Math.round(behind) }));
      return out;
    }
    const dmg = metric("damage");
    if (dmg?.reference) {
      const x = against(dmg, "reference");
      const diff = pct(Math.abs(dmg.mine / dmg.reference - 1) * 100);
      out.push(rich(x === "good" ? "perf.combat.damageGood" : x === "bad" ? "perf.combat.damageBad" : "perf.combat.damageEven", { pct: diff, tier }));
    }
    const d = metric("deaths");
    if (d?.reference) {
      const x = against(d, "reference");
      out.push(rich(x === "good" ? "perf.combat.deathsGood" : x === "bad" ? "perf.combat.deathsBad" : "perf.combat.deathsEven", { n: num(d.mine), avg: statValue("deaths", d.reference) }));
    }
    return out;
  });
  function key(e: KeyboardEvent, c: Cat) {
    if (e.key !== "Enter" && e.key !== " ") return;
    e.preventDefault();
    chosen = c;
  }
</script>

<!-- Pilha de `n` moedas com o centro em `cx` e a base em `bottom` (coordenadas do desenho, 64 × 64). -->
{#snippet coins(cx: number, bottom: number, n: number)}
  {@const top = bottom - n * 6}
  <path d="M{cx - 10} {top}V{bottom}A10 3.6 0 0 0 {cx + 10} {bottom}V{top}" />
  {#each { length: n - 1 } as _, i (i)}<path class="line" d="M{cx - 10} {bottom - (i + 1) * 6}A10 3.6 0 0 0 {cx + 10} {bottom - (i + 1) * 6}" />{/each}
  <ellipse cx={cx} cy={top} rx="10" ry="3.6" />
  <ellipse class="line" cx={cx} cy={top} rx="5.6" ry="1.9" />
{/snippet}

{#if base || r.rift}
  <div class="versus">
    <span>{t("review.vs")}</span>
    <div class="seg lc-seg" role="group">
      <!-- O elo é a primeira opção e já escolhe qual (no Rift): trocar busca a média desse elo. -->
      <!-- O botão é só a cara (pega o estilo do tema); quem recebe o clique é o <select> transparente por cima. -->
      {#if r.rift}
        <button class="tier" class:on={base === "reference"} aria-hidden="true" tabindex="-1" bind:offsetWidth={tierWidth} style:--tc={tierColor}>
          {shownTier ? tierName(shownTier.toUpperCase()) : "—"}<i>▾</i>
        </button>
        <select class="pick-tier" aria-label={t("perf.tier")} value={shownTier} style:width="{tierWidth}px" onclick={() => (picked = "reference")} onchange={chooseTier}>
          {#each RANK_IDS as x (x)}<option value={x}>{tierName(x.toUpperCase())}</option>{/each}
        </select>
      {/if}
      {#each bases.filter((b) => !(r.rift && b === "reference")) as b (b)}
        <button class:on={b === base} aria-pressed={b === base} title={b === "opponent" ? t("review.opponent") : b === "usual" ? t("review.usualTip", { n: r.usualGames }) : undefined} onclick={() => (picked = b)}>
          {#if b === "opponent"}<img src={championIcon(r.opponent)} alt="" />{/if}{baseName(b)}
        </button>
      {/each}
    </div>
    {#if app.reviewLoading}<span class="small">{t("review.loading")}</span>{/if}
  </div>
{/if}
<div class="cards">
  {#each cards as c (c.id)}
    {@const m = c.ring!}
    {@const d = gap(m)}
    {@const pick = cats.includes(c.id as Cat) ? (c.id as Cat) : null}
    <!-- A economia e o combate escolhem o gráfico de baixo; o mapa não tem curva. -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex (com tabindex, o cartão tem role="button") -->
    <section class="card {format}" class:pick class:on={!!pick && pick === cat} data-ui="match-card"
      role={pick ? "button" : undefined} tabindex={pick ? 0 : undefined} aria-pressed={pick ? pick === cat : undefined}
      onclick={pick ? () => (chosen = pick) : undefined} onkeydown={pick ? (e) => key(e, pick) : undefined}>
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

{#if cat && points.length > 1}
  <section class="detail" data-ui="match-performance">
    <div class="top">
      <h3>{t(`perf.${cat}Title`)}</h3>
      <div class="legend">
        {#if refPoints.length}<span><i style:background={lineColor}></i>{lineName}</span>{/if}
        <span><i class="you"></i>{t("perf.you")}</span>
      </div>
    </div>
    {#if headline.length}
      <div class="headline">
        {#each headline as line, i (i)}<p>{#each line as part, k (k)}{#if part.hl}<mark>{part.text}</mark>{:else}{part.text}{/if}{/each}</p>{/each}
      </div>
    {/if}
    <LineChart {points} ref={refPoints.length ? refPoints : null} refColor={lineColor} {bands} {ticks} {xTicks} {tip} min={0} max={ceil} height={150} area={false} label={t(`perf.chart.${stat}`)} />
    <p class="axis">{t(`perf.chart.${stat}`)}{#if stat === "gold"} · {t("perf.goldNote")}{/if}</p>
  </section>
{/if}

<style>
  .small { font-size: var(--t-xs); }
  /* O elo dentro do seletor: um botão do .lc-seg (na cor do elo quando escolhido) com o <select> por cima. */
  .seg { position: relative; }
  .seg .tier.on { color: var(--tc); }
  .tier i { font-style: normal; font-size: var(--t-2xs); opacity: 0.7; }
  .pick-tier { position: absolute; inset-block: 2px; inset-inline-start: 2px; opacity: 0; cursor: pointer; font-size: var(--t-xs); }
  .seg:has(.pick-tier:hover) .tier { color: var(--text); }
  .seg:has(.pick-tier:hover) .tier.on { color: var(--tc); }
  .seg:has(.pick-tier:focus-visible) .tier { outline: 2px solid var(--gold); outline-offset: 1px; }
  option { color: var(--text); background: var(--bg); }
  /* Cartão que escolhe o gráfico: a borda acende no escolhido. */
  .card.pick { cursor: pointer; transition: border-color 0.15s; }
  .card.pick:hover { border-color: color-mix(in srgb, var(--gold) 40%, var(--card-border)); }
  .card.pick:focus-visible { outline: 2px solid var(--gold); outline-offset: 2px; }
  .card.on { border-color: var(--gold); box-shadow: inset 0 1px 0 color-mix(in srgb, var(--text) 7%, transparent), 0 0 0 1px var(--gold), var(--shadow); }
  .detail { display: grid; gap: 6px; min-width: 0; padding: 12px 16px 8px; background: var(--panel); background-image: var(--panel-image); border: var(--bw) solid var(--card-border); border-radius: var(--r-md); box-shadow: var(--shadow); }
  .detail .top { display: flex; align-items: center; justify-content: space-between; gap: 12px; min-width: 0; }
  .detail h3 { margin: 0; font-size: var(--t-sm); color: var(--muted); font-weight: 600; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
  .headline p { margin: 0 0 2px; font-size: var(--t-base); font-weight: 600; line-height: 1.4; }
  mark { background: none; color: var(--gold); }
  .legend { display: flex; gap: 14px; flex: none; font-size: var(--t-xs); }
  .legend span { display: flex; align-items: center; gap: 6px; white-space: nowrap; }
  .legend i { width: 9px; height: 9px; border-radius: 50%; }
  .legend i.you { background: var(--gold); }
  .axis { margin: 0; text-align: center; color: var(--muted); font-size: var(--t-xs); }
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
