// Contas dos cartões do resumo da partida (`SummaryCards.svelte`): o CS por fase, contra o que cada número se
// compara, a escala do gráfico minuto a minuto e o texto montado por regra (só contra a média do elo).
import { i18n, num, pct, t } from "$lib/i18n/index.svelte";
import type { Averages, Review, ReviewMetric, ReviewRow } from "$lib/types";
import { minuteTicks, niceStep, rungs } from "./chart";
import { against, expected, statValue, tierName, type Base } from "./profile";

export type Tone = "good" | "even" | "bad";
/** Uma barra: a métrica e o nome. */
export interface Bar { m: ReviewMetric; name: string }

// ----- minuto a minuto -----

/** Valor da série em `m` minutos (interpolado entre os quadros de cada minuto; `xs` em minutos). */
export function seriesAt(xs: number[], ys: number[], m: number): number {
  if (!ys.length) return 0;
  if (m <= xs[0]) return ys[0];
  for (let i = 1; i < xs.length && i < ys.length; i++) {
    if (xs[i] >= m) return ys[i - 1] + ((m - xs[i - 1]) / (xs[i] - xs[i - 1] || 1)) * (ys[i] - ys[i - 1]);
  }
  return ys[Math.min(ys.length, xs.length) - 1];
}

/** A curva do CS da média do elo que vem pronta do Rust (a forma da rota), se todo ponto a tem. */
export const referenceCs = (r: Review): number[] | null =>
  r.points.every((p) => p.referenceCs !== null) ? r.points.map((p) => p.referenceCs!) : null;

/** O que a média do elo dá em cada minuto: a curva da rota, senão a regra por duração (`expected`). */
export interface Curves { xs: number[]; refCs: number[] | null; avg: Averages | undefined }

/** CS da média do elo em `m` minutos: a curva da rota (a regra por duração de `expected` só vale para a partida
 *  inteira e dava CS demais no começo); sem ela, a regra. */
export const avgCsAt = (c: Curves, m: number) => (c.refCs ? seriesAt(c.xs, c.refCs, m) : c.avg ? expected(c.avg, "cs", m) : 0);

export const PHASES = [["lane", 0, 14], ["mid", 14, 25], ["late", 25, Infinity]] as const;
export type Phase = (typeof PHASES)[number][0];
export interface PhaseBar extends Bar { phase: Phase; from: number; to: number }

/** CS de cada fase que a partida alcançou: o seu, o da média do elo (pela curva da rota) e o do oponente. */
export function csPhases(r: Review, c: Curves, me: ReviewRow | undefined, foe: ReviewRow | undefined): PhaseBar[] {
  if (!r.rift || !r.metrics.some((m) => m.id === "cs") || !me?.series.cs.length) return [];
  const end = c.xs.at(-1) ?? 0;
  const xs = c.xs;
  return PHASES.filter(([, a]) => end > a + 1).map(([phase, a, b]) => {
    const to = Math.min(b, end);
    return {
      phase, from: a, to, name: t(`perf.phase.${phase}`),
      m: {
        id: `cs${a}`, mine: seriesAt(xs, me.series.cs, to) - seriesAt(xs, me.series.cs, a), lowerBetter: false, verdict: null, usual: null,
        reference: c.avg ? avgCsAt(c, to) - avgCsAt(c, a) : null,
        opponent: foe?.series.cs.length ? seriesAt(xs, foe.series.cs, to) - seriesAt(xs, foe.series.cs, a) : null,
      },
    };
  });
}

// ----- contra o quê -----

/** Fim da escala: um pouco além do maior valor conhecido (porcentagens vão até 100). */
export const scaleEnd = (m: ReviewMetric, ring = false) =>
  ring && m.id === "kp" ? 1 : Math.max(m.mine, m.reference ?? 0, m.opponent ?? 0, m.usual ?? 0, 1e-9) * 1.15;

/** Nem tudo existe em toda comparação (o lolalytics não tem visão nem dano a torres): sem o dado da escolhida
 *  (`base`), vale o oponente e, por último, a sua média. */
export const usedBase = (m: ReviewMetric, base: Base | null): Base | null =>
  [base, "opponent" as Base, "usual" as Base].find((b): b is Base => !!b && m[b] !== null) ?? null;

/** O número com que `m` se compara. */
export const otherValue = (m: ReviewMetric, base: Base | null) => {
  const b = usedBase(m, base);
  return b && m[b];
};

export const toneOf = (m: ReviewMetric, base: Base | null): Tone => {
  const b = usedBase(m, base);
  return b ? against(m, b) : "even";
};

/** Diferença em % para a comparação (null sem ela). */
export const gapOf = (m: ReviewMetric, base: Base | null) => {
  const o = otherValue(m, base);
  return o && o > 0 ? Math.round((m.mine / o - 1) * 100) : null;
};

/** "+12%", "−5%", "0%". */
export const signedPct = (n: number) => `${n > 0 ? "+" : n < 0 ? "−" : ""}${Math.abs(n)}%`;

// ----- o gráfico -----

/** Eixo dos valores do gráfico até `top`: o passo, o fim e as marcas (ouro em "k"). */
export function valueAxis(top: number, gold: boolean) {
  const step = niceStep(top, rungs([25, 50, 100, 250, 500, 1000, 2500, 5000, 10000], 5), 20000);
  const ceil = Math.ceil((top * 1.04) / step) * step;
  const ticks = Array.from({ length: Math.round(ceil / step) + 1 }, (_, i) => ({ y: i * step, label: gold && i ? `${(i * step) / 1000}k` : num(i * step) }));
  return { step, ceil, ticks };
}

/** Marcas do tempo (minutos): o zero e de 5 em 5 até um minuto antes do fim. */
export const timeTicks = (end: number) => [{ x: 0, label: "0" }, ...minuteTicks(end, { margin: 1 }).map((m) => ({ x: m, label: `${m}` }))];

// ----- o texto -----

/** Partes de uma frase traduzida, com os números marcados para destacar. */
export interface Part { text: string; hl: boolean }

export function rich(key: string, params: Record<string, string | number> = {}): Part[] {
  const marked = Object.fromEntries(Object.entries(params).map(([k, v]) => [k, k === "tier" || k === "list" ? String(v) : `\u0002${v}\u0003`]));
  return t(key, marked).split(/(\u0002[^\u0003]*\u0003)/).filter(Boolean).map((s) => (s.startsWith("\u0002") ? { text: s.slice(1, -1), hl: true } : { text: s, hl: false }));
}

const list = (ids: Phase[]) => new Intl.ListFormat(i18n.tag, { type: "conjunction" }).format(ids.map((id) => t(`perf.phase.${id}`)));

interface Point { x: number; y: number }
/** O que mostrar no gráfico do cartão escolhido (`cat`) e com que curva ele se compara (`lineBase`). */
export interface HeadlineInput {
  r: Review;
  cat: "farm" | "combat" | null;
  lineBase: "reference" | "opponent" | null;
  phases: PhaseBar[];
  xs: number[];
  points: Point[];
  refPoints: Point[];
}

/** As frases em cima do gráfico (só contra a média do elo: as frases falam da média). */
export function headline({ r, cat, lineBase, phases, xs, points, refPoints }: HeadlineInput): Part[][] {
  const avg = r.reference?.averages;
  if (!avg || lineBase !== "reference" || !cat) return [];
  const metric = (id: string) => r.metrics.find((m) => m.id === id);
  const tier = tierName(r.reference!.tier);
  const out: Part[][] = [];
  if (cat === "farm") {
    const tones = phases.map((p) => ({ id: p.phase, tone: against(p.m, lineBase) }));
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
}
