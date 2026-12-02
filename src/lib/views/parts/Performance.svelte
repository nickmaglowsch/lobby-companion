<script lang="ts">
  // Aba "Desempenho": você contra o campeão na lane num elo à escolha (lolalytics), por categoria.
  // Combate: dano, abates, mortes. Farm: CS por fase. Cada uma com um texto do que foi bem ou mal e
  // um gráfico minuto a minuto, seu contra a média. Nada de nota: o anel é a estatística, a marca é a
  // média e a palavra é o mesmo corte de 12% do resto da análise.
  import { REVIEW_TIERS, type Review, type ReviewMetric, type ReviewTip } from "$lib/api";
  import { app } from "$lib/app.svelte";
  import { i18n, num, pct, t } from "$lib/i18n/index.svelte";
  import Gauge from "./Gauge.svelte";
  import LineChart from "./LineChart.svelte";
  import { expected, statName, statValue, tierName, tipText } from "./profile";

  let { r }: { r: Review } = $props();
  type Cat = "combat" | "farm";
  type Tone = "good" | "even" | "bad";
  const MARGIN = 0.12;
  const FARM_TIPS = ["cs", "farmDrop", "laneCs", "laneGold"];

  const me = $derived(r.rows.find((x) => x.me));
  const ref = $derived(r.reference);
  const avg = $derived(ref?.averages);
  const metric = (id: string) => r.metrics.find((m) => m.id === id);
  const cats = $derived<Cat[]>(metric("cs") ? ["farm", "combat"] : ["combat"]);
  let picked = $state<Cat>("farm");
  const cat = $derived<Cat>(cats.includes(picked) ? picked : cats[0]);

  // O elo na caixa: o pedido; sem pedido, o que veio ("master_plus" quando faltou gente no alvo).
  const shownTier = $derived(app.reviewTier ?? (ref ? (REVIEW_TIERS.includes(ref.tier) ? ref.tier : "master") : null));
  const tierLabel = $derived(ref ? tierName(ref.tier) : "");
  const tierColor = $derived(`var(--rank-${(shownTier ?? "silver").replace("_plus", "")})`);

  const tone = (mine: number, other: number | null, lowerBetter = false): Tone => {
    if (!other || other <= 0) return "even";
    const gain = (mine / other - 1) * (lowerBetter ? -1 : 1);
    return gain >= MARGIN ? "good" : gain <= -MARGIN ? "bad" : "even";
  };
  const word = (x: Tone) => t(x === "good" ? "perf.above" : x === "bad" ? "perf.below" : "perf.even");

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
  // O cliente não dá o dano minuto a minuto: no combate, o gráfico é do ouro.
  const stat = $derived(cat === "farm" ? ("cs" as const) : ("gold" as const));
  const mine = $derived(me ? me.series[stat] : []);
  const theirs = $derived(avg ? xs.map((m) => expected(avg, stat, m)) : []);

  // ----- fases (farm) -----
  const PHASES = [["lane", 0, 14], ["mid", 14, 25], ["late", 25, Infinity]] as const;
  const phases = $derived(
    !avg || !me
      ? []
      : PHASES.filter(([, a]) => end > a + 1).map(([id, a, b]) => {
          const to = Math.min(b, end);
          const cs = at(me.series.cs, to) - at(me.series.cs, a);
          const avgCs = expected(avg, "cs", to) - expected(avg, "cs", a);
          return { id, from: a, to, mine: cs, other: avgCs, tone: tone(cs, avgCs) };
        }),
  );

  // ----- barras -----
  interface Bar { name: string; mine: number; other: number | null; text: string; otherText: string; tone: Tone; note: string }
  const fromMetric = (m: ReviewMetric | undefined, usual = false): Bar[] => {
    if (!m) return [];
    const other = usual ? m.usual : m.reference;
    return [{
      name: statName(m.id), mine: m.mine, other, text: statValue(m.id, m.mine), otherText: other === null ? "" : statValue(m.id, other),
      tone: tone(m.mine, other, m.lowerBetter), note: usual ? t("review.usual") : tierLabel,
    }];
  };
  const bars = $derived<Bar[]>(
    cat === "farm"
      ? phases.map((p) => ({ name: t(`perf.phase.${p.id}`), mine: p.mine, other: p.other, text: num(Math.round(p.mine)), otherText: num(Math.round(p.other)), tone: p.tone, note: tierLabel }))
      : [...fromMetric(metric("takedowns")), ...fromMetric(metric("deaths")), ...fromMetric(metric("kp"), true)],
  );
  const scaleOf = (b: Bar) => Math.max(b.mine, b.other ?? 0, 1e-9) * 1.2;

  // ----- anel -----
  const main = $derived(metric(cat === "farm" ? "cs" : "damage"));
  const ringScale = $derived(main ? Math.max(main.mine, main.reference ?? 0, 1e-9) * 1.25 : 1);
  const ringTone = $derived<Tone>(main ? tone(main.mine, main.reference, main.lowerBetter) : "even");

  // ----- texto -----
  /** Partes de uma frase traduzida, com os números marcados para destacar. */
  interface Part { text: string; hl: boolean }
  function rich(key: string, params: Record<string, string | number> = {}): Part[] {
    const marked = Object.fromEntries(Object.entries(params).map(([k, v]) => [k, k === "tier" || k === "list" ? String(v) : `\u0002${v}\u0003`]));
    return t(key, marked).split(/(\u0002[^\u0003]*\u0003)/).filter(Boolean).map((s) => (s.startsWith("\u0002") ? { text: s.slice(1, -1), hl: true } : { text: s, hl: false }));
  }
  const list = (ids: string[]) => new Intl.ListFormat(i18n.tag, { type: "conjunction" }).format(ids.map((id) => t(`perf.phase.${id}`)));
  const headline = $derived.by((): Part[][] => {
    if (!avg) return [];
    if (cat === "farm") {
      const good = phases.filter((p) => p.tone === "good").map((p) => p.id);
      const bad = phases.filter((p) => p.tone === "bad").map((p) => p.id);
      const out: Part[][] = [];
      if (phases.length && good.length === phases.length) out.push(rich("perf.farm.allGood", { tier: tierLabel }));
      else if (phases.length && bad.length === phases.length) out.push(rich("perf.farm.allBad", { tier: tierLabel }));
      else {
        if (good.length) out.push(rich("perf.farm.above", { list: list(good) }));
        if (bad.length) out.push(rich("perf.farm.below", { list: list(bad) }));
        // Nenhuma fase passou do corte, mas o total pode passar (o anel): o texto segue o anel.
        if (!good.length && !bad.length) out.push(rich(ringTone === "good" ? "perf.farm.totalGood" : ringTone === "bad" ? "perf.farm.totalBad" : "perf.farm.even", { tier: tierLabel }));
      }
      // A maior diferença para a média, na direção que mais pesou.
      const diffs = mine.map((v, i) => v - (theirs[i] ?? 0));
      const hi = diffs.indexOf(Math.max(...diffs));
      const lo = diffs.indexOf(Math.min(...diffs));
      const ahead = diffs[hi] ?? 0;
      const behind = -(diffs[lo] ?? 0);
      if (ahead >= 8 && ahead >= behind) out.push(rich("perf.farm.ahead", { min: Math.round(xs[hi]), n: Math.round(ahead) }));
      else if (behind >= 8) out.push(rich("perf.farm.behind", { min: Math.round(xs[lo]), n: Math.round(behind) }));
      return out;
    }
    const out: Part[][] = [];
    const dmg = metric("damage");
    if (dmg?.reference) {
      const x = tone(dmg.mine, dmg.reference);
      const gap = pct(Math.abs(dmg.mine / dmg.reference - 1) * 100);
      out.push(rich(x === "good" ? "perf.combat.damageGood" : x === "bad" ? "perf.combat.damageBad" : "perf.combat.damageEven", { pct: gap, tier: tierLabel }));
    }
    const d = metric("deaths");
    if (d?.reference) {
      const x = tone(d.mine, d.reference, true);
      out.push(rich(x === "good" ? "perf.combat.deathsGood" : x === "bad" ? "perf.combat.deathsBad" : "perf.combat.deathsEven", { n: num(d.mine), avg: statValue("deaths", d.reference) }));
    }
    return out;
  });

  // ----- gráfico -----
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
  const bands = $derived(cat === "farm" ? phases.filter((p) => p.tone !== "even").map((p) => ({ from: p.from, to: p.to, good: p.tone === "good" })) : []);
  const tip = (i: number) =>
    `${Math.round(xs[i])} min · ${t("perf.you")} ${num(Math.round(points[i].y))} · ${tierLabel} ${num(Math.round(refPoints[i]?.y ?? 0))}`;

  // ----- pontos bons e ruins desta categoria -----
  const mineTips = (list: ReviewTip[]) => list.filter((x) => FARM_TIPS.includes(x.id) === (cat === "farm"));
  const bad = $derived(mineTips(r.tips));
  const good = $derived(mineTips(r.highlights));
</script>

<div class="perf" data-ui="match-performance">
  <div class="head">
    <label class="pick" style:--tc={tierColor}>
      <span class="sr">{t("perf.tier")}</span>
      <select value={shownTier} disabled={!r.rift} onchange={(e) => app.setReviewTier((e.currentTarget as HTMLSelectElement).value)}>
        {#each REVIEW_TIERS as x (x)}<option value={x}>{tierName(x.toUpperCase())}</option>{/each}
      </select>
    </label>
    <p>{t("perf.title", { champ: app.champName(r.champion) })}{#if ref}{" "}<b style:color={tierColor}>{tierLabel}</b>{/if}</p>
    {#if app.reviewLoading}<span class="muted small">{t("review.loading")}</span>{/if}
  </div>

  {#if !ref}
    <p class="muted empty">{t(r.rift ? "review.noRef" : "perf.noRift")}</p>
  {:else}
    <section class="panel body">
      <div class="side">
        {#if main}
          <div class="ring">
            <Gauge value={main.mine / ringScale} mark={main.reference === null ? null : main.reference / ringScale} text={statValue(main.id, main.mine)} label={statName(main.id)} tone={ringTone} />
            <b>{t(`perf.${cat}`)}</b>
            <span class="word {ringTone}">{word(ringTone)}</span>
          </div>
        {/if}
        {#if cat === "farm" && bars.length}<h3>{t("perf.csByPhase")}</h3>{/if}
        <ul class="bars">
          {#each bars as b (b.name)}
            <li>
              <span class="name">{b.name}</span><b class={b.tone}>{b.text}</b>
              <span class="track" title="{b.note}: {b.otherText}">
                <i class={b.tone} style:width="{Math.min(100, (b.mine / scaleOf(b)) * 100)}%"></i>
                {#if b.other !== null}<em style:inset-inline-start="{Math.min(100, (b.other / scaleOf(b)) * 100)}%"></em>{/if}
              </span>
              {#if b.other !== null}<small class="muted">{b.note}: {b.otherText}</small>{/if}
            </li>
          {/each}
        </ul>
        <div class="cats lc-seg" role="tablist">
          {#each cats as c (c)}<button role="tab" aria-selected={cat === c} class:on={cat === c} onclick={() => (picked = c)}>{t(`perf.${c}`)}</button>{/each}
        </div>
      </div>

      <div class="main">
        <h3>{t(`perf.${cat}Title`)}</h3>
        <div class="headline">
          {#each headline as line, i (i)}<p>{#each line as part, k (k)}{#if part.hl}<mark>{part.text}</mark>{:else}{part.text}{/if}{/each}</p>{/each}
        </div>
        {#if points.length > 1}
          <div class="legend">
            <span><i style:background={tierColor}></i>{t("perf.avg", { tier: tierLabel })}</span>
            <span><i class="you"></i>{t("perf.you")}</span>
          </div>
          <LineChart {points} ref={refPoints} refColor={tierColor} {bands} {ticks} {xTicks} {tip} min={0} max={ceil} height={190} area={false} label={t(`perf.chart.${stat}`)} />
          <p class="muted small axis">{t(`perf.chart.${stat}`)}</p>
        {/if}
      </div>
    </section>

    <div class="cols">
      <section>
        <h2>{t("review.improve")}</h2>
        {#each bad as x (x.id)}
          {@const [title, hint] = tipText(r, x, false)}
          <div class="tip bad"><i>▼</i><div><b>{title}</b>{#if hint}<span class="muted">{hint}</span>{/if}</div></div>
        {:else}<p class="muted small">{t("perf.nothingBad")}</p>{/each}
      </section>
      <section>
        <h2>{t("review.good")}</h2>
        {#each good as x (x.id)}
          {@const [title] = tipText(r, x, true)}
          <div class="tip good"><i>▲</i><div><b>{title}</b></div></div>
        {:else}<p class="muted small">{t("perf.nothingGood")}</p>{/each}
      </section>
    </div>
    <p class="muted small note">{t("perf.note", { n: num(ref.averages.n), tier: tierLabel })}{#if stat === "gold"} {t("perf.goldNote")}{/if}</p>
  {/if}
</div>

<style>
  .perf { display: grid; gap: calc(10px * var(--gap)); align-content: start; }
  .head { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; }
  .head p { margin: 0; font-size: var(--t-base); }
  .sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); }
  select {
    appearance: none; height: 30px; padding: 0 28px 0 12px; border-radius: var(--r-sm); cursor: pointer;
    background: var(--panel-2) url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' width='10' height='6'%3E%3Cpath d='M0 0l5 6 5-6z' fill='%23999'/%3E%3C/svg%3E") no-repeat right 10px center;
    color: var(--tc); border: 1px solid color-mix(in srgb, var(--tc) 55%, var(--line)); font: 600 var(--t-md) var(--font);
  }
  select:focus-visible { outline: 2px solid var(--tc); outline-offset: 1px; }
  option { color: var(--text); background: var(--bg); }
  .panel { min-width: 0; background: var(--panel); background-image: var(--panel-image); border: var(--bw) solid var(--card-border); border-radius: var(--r-md); box-shadow: var(--shadow); }
  .body { display: grid; grid-template-columns: minmax(220px, 280px) minmax(0, 1fr); gap: 18px; padding: 14px 16px; }
  .side { display: grid; gap: 12px; align-content: start; padding: 14px; border-radius: var(--r-md); background: linear-gradient(180deg, color-mix(in srgb, var(--text) 4%, transparent), transparent 50%), color-mix(in srgb, var(--bg) 45%, transparent); box-shadow: inset 0 1px 0 color-mix(in srgb, var(--text) 6%, transparent); }
  .ring { display: grid; justify-items: center; gap: 2px; }
  .ring :global(.gauge) { width: 150px; }
  .ring b { font-size: var(--t-lg); }
  .word { font-size: var(--t-sm); color: var(--muted); }
  .word.good { color: var(--good); }
  .word.bad { color: var(--bad); }
  h3 { margin: 0; font-size: var(--t-sm); color: var(--muted); font-weight: 600; }
  .bars { list-style: none; margin: 0; padding: 0; display: grid; gap: 12px; }
  .bars li { display: grid; grid-template-columns: minmax(0, 1fr) auto; gap: 4px 8px; font-size: var(--t-md); }
  .bars .name { font-weight: 600; }
  .bars b { font-variant-numeric: tabular-nums; }
  /* Mesma barra dos cartões do resumo: trilho translúcido, degradê com brilho, comparação como traço fino. */
  .track { grid-column: 1 / -1; position: relative; height: 6px; border-radius: 999px; background: color-mix(in srgb, var(--text) 9%, transparent); overflow: visible; }
  .track i { --c: var(--muted); position: absolute; inset-block: 0; inset-inline-start: 0; max-width: 100%; border-radius: inherit; background: linear-gradient(90deg, color-mix(in srgb, var(--c) 55%, transparent), var(--c)); box-shadow: 0 0 8px color-mix(in srgb, var(--c) 35%, transparent); }
  .track i:dir(rtl) { background: linear-gradient(270deg, color-mix(in srgb, var(--c) 55%, transparent), var(--c)); }
  .track em { position: absolute; top: -3px; bottom: -3px; width: 2px; margin-inline-start: -1px; background: var(--gold); border-radius: 2px; box-shadow: 0 0 0 1px color-mix(in srgb, var(--panel) 70%, transparent); }
  .good { color: var(--good); }
  .bad { color: var(--bad); }
  .track i.good { --c: var(--good); }
  .track i.bad { --c: var(--bad); }
  .track i.even { --c: color-mix(in srgb, var(--text) 72%, var(--muted)); }
  .bars small { grid-column: 1 / -1; font-size: var(--t-xs); }
  .cats { justify-self: center; margin-top: 4px; }
  .cats button { padding-inline: 14px; font-size: var(--t-sm); }
  .main { display: grid; gap: 8px; align-content: start; min-width: 0; }
  .headline p { margin: 0 0 4px; font-size: var(--t-lg); font-weight: 600; line-height: 1.4; }
  mark { background: none; color: var(--gold); }
  .legend { display: flex; justify-content: flex-end; gap: 14px; font-size: var(--t-xs); }
  .legend span { display: flex; align-items: center; gap: 6px; }
  .legend i { width: 9px; height: 9px; border-radius: 50%; }
  .legend i.you { background: var(--gold); }
  .axis { margin: 0; text-align: center; }
  h2 { margin: 0 0 6px; font-size: calc(var(--t-sm) * var(--hs)); color: var(--h-color); font-family: var(--font-head); text-transform: var(--h-case); font-weight: var(--h-weight); letter-spacing: var(--h-space); }
  .cols { display: grid; grid-template-columns: minmax(0, 1fr) minmax(0, 1fr); gap: 16px; }
  .tip { --c: var(--muted); display: grid; grid-template-columns: auto minmax(0, 1fr); gap: 8px; padding: 6px 10px; margin-bottom: 6px; background: linear-gradient(90deg, color-mix(in srgb, var(--c) 10%, transparent), transparent 60%), var(--panel); border-radius: var(--r-sm); border-inline-start: 3px solid var(--c); font-size: var(--t-sm); line-height: 1.35; color: var(--text); }
  .tip > div { display: grid; min-width: 0; }
  .tip > i { color: var(--c); font-size: var(--t-2xs); line-height: 2; font-style: normal; }
  .tip b { font-weight: 600; }
  .tip.bad { --c: var(--bad); }
  .tip.good { --c: var(--good); }
  .small { font-size: var(--t-xs); }
  .note { margin: 0; }
  .empty { padding: 40px 24px; text-align: center; }
  @media (max-width: 760px) {
    .body, .cols { grid-template-columns: minmax(0, 1fr); }
  }
</style>
