// Contas do resumo da partida (`summary.ts`). Números inventados; textos do `en.json`.
import { describe, expect, it } from "vitest";
import type { Averages, Review, ReviewMetric, ReviewRow } from "$lib/types";
import { avgCsAt, csPhases, gapOf, headline, otherValue, referenceCs, rich, scaleEnd, seriesAt, signedPct, timeTicks, toneOf, usedBase, valueAxis } from "./summary";

const metric = (over: Partial<ReviewMetric>): ReviewMetric => ({ id: "cs", mine: 100, reference: null, opponent: null, usual: null, lowerBetter: false, verdict: null, ...over });
const avg: Averages = { n: 1000, minutes: 30, kills: 5, deaths: 5, assists: 5, gold: 12000, cs: 210, damage: 20000, taken: 20000 };
const row = (cs: number[], over: Partial<ReviewRow> = {}) => ({ me: false, ally: true, lane: "middle", series: { cs, gold: [], level: [] }, ...over }) as ReviewRow;
const review = (over: Partial<Review>): Review =>
  ({ rift: true, metrics: [], points: [], rows: [], reference: null, ...over }) as Review;

describe("seriesAt", () => {
  const xs = [0, 1, 2, 3];
  it("interpola entre os quadros e para nas pontas", () => {
    expect(seriesAt(xs, [0, 10, 20, 40], 1.5)).toBe(15);
    expect(seriesAt(xs, [0, 10, 20, 40], -1)).toBe(0);
    expect(seriesAt(xs, [0, 10, 20, 40], 9)).toBe(40);
    expect(seriesAt(xs, [0, 10], 9)).toBe(10);
    expect(seriesAt(xs, [], 1)).toBe(0);
  });
});

describe("CS por fase", () => {
  const xs = Array.from({ length: 31 }, (_, i) => i);
  const points = xs.map((x) => ({ t: x * 60000, win: null, teamGold: 0, laneGold: null, referenceCs: x * 6 }));
  const me = row(xs.map((x) => x * 7), { me: true });
  const foe = row(xs.map((x) => x * 5), { ally: false });
  const r = review({ points, metrics: [metric({ id: "cs" })] });

  it("referenceCs: a curva só quando todo ponto a tem", () => {
    expect(referenceCs(r)).toEqual(xs.map((x) => x * 6));
    expect(referenceCs(review({ points: [...points.slice(1), { ...points[0], referenceCs: null }] }))).toBeNull();
  });
  it("avgCsAt: a curva da rota, senão a regra por duração, senão zero", () => {
    expect(avgCsAt({ xs, refCs: referenceCs(r), avg }, 10)).toBe(60);
    expect(avgCsAt({ xs, refCs: null, avg }, 30)).toBeCloseTo(210);
    expect(avgCsAt({ xs, refCs: null, avg: undefined }, 10)).toBe(0);
  });
  it("as fases que a partida alcançou, com a média e o oponente", () => {
    const p = csPhases(r, { xs, refCs: referenceCs(r), avg }, me, foe);
    expect(p.map((x) => [x.phase, x.from, x.to])).toEqual([["lane", 0, 14], ["mid", 14, 25], ["late", 25, 30]]);
    expect(p[0].name).toBe("Laning phase");
    expect(p[0].m).toMatchObject({ id: "cs0", mine: 98, reference: 84, opponent: 70 });
    // Sem média do elo, sem a referência (mesmo com a curva).
    expect(csPhases(r, { xs, refCs: referenceCs(r), avg: undefined }, me, undefined)[1].m).toMatchObject({ mine: 77, reference: null, opponent: null });
  });
  it("nada fora do Rift, sem a métrica de CS ou sem a sua série", () => {
    const c = { xs, refCs: null, avg };
    expect(csPhases({ ...r, rift: false }, c, me, foe)).toEqual([]);
    expect(csPhases({ ...r, metrics: [] }, c, me, foe)).toEqual([]);
    expect(csPhases(r, c, row([]), foe)).toEqual([]);
    expect(csPhases(r, { ...c, xs: xs.slice(0, 2) }, me, foe)).toEqual([]);
  });
});

describe("contra o quê", () => {
  const m = metric({ mine: 130, reference: 100, opponent: 160, usual: null });
  it("a escolhida se tem o dado; senão o oponente; por último, a sua média", () => {
    expect(usedBase(m, "reference")).toBe("reference");
    expect(usedBase(m, "usual")).toBe("opponent");
    expect(usedBase(metric({ usual: 90 }), null)).toBe("usual");
    expect(usedBase(metric({}), "reference")).toBeNull();
    expect(otherValue(m, "usual")).toBe(160);
    expect(otherValue(metric({}), null)).toBeNull();
  });
  it("tom, diferença e sinal", () => {
    expect(toneOf(m, "reference")).toBe("good");
    expect(toneOf(m, "opponent")).toBe("bad");
    expect(toneOf(metric({}), null)).toBe("even");
    expect(gapOf(m, "reference")).toBe(30);
    expect(gapOf(m, "opponent")).toBe(-19);
    expect(gapOf(metric({ reference: 0 }), "reference")).toBeNull();
    expect([signedPct(10), signedPct(-8), signedPct(0)]).toEqual(["+10%", "−8%", "0%"]);
  });
  it("fim da escala: 15% além do maior; a participação no anel vai até 100%", () => {
    expect(scaleEnd(m)).toBeCloseTo(184);
    expect(scaleEnd(metric({ id: "kp", mine: 0.5 }), true)).toBe(1);
    expect(scaleEnd(metric({ id: "kp", mine: 0.5 }))).toBeCloseTo(0.575);
  });
});

describe("eixos do gráfico", () => {
  it("valueAxis: passo pela régua (até 5 marcas), fim um pouco acima e ouro em k", () => {
    const cs = valueAxis(230, false);
    expect([cs.step, cs.ceil]).toEqual([50, 250]);
    expect(cs.ticks.map((x) => x.label)).toEqual(["0", "50", "100", "150", "200", "250"]);
    const gold = valueAxis(14000, true);
    expect([gold.step, gold.ceil]).toEqual([5000, 15000]);
    expect(gold.ticks.at(-1)).toEqual({ y: 15000, label: "15k" });
    expect(valueAxis(60000, true).step).toBe(20000);
  });
  it("timeTicks: o zero e de 5 em 5 até um minuto antes do fim", () => {
    expect(timeTicks(16).map((x) => x.x)).toEqual([0, 5, 10]);
    expect(timeTicks(0)).toEqual([{ x: 0, label: "0" }]);
  });
});

describe("texto", () => {
  it("rich marca os números e deixa o elo e a lista como texto", () => {
    expect(rich("perf.farm.ahead", { min: 12, n: 9 })).toEqual([
      { text: "At ", hl: false }, { text: "12", hl: true }, { text: " min, you had ", hl: false }, { text: "9", hl: true }, { text: " more CS than the average.", hl: false },
    ]);
    expect(rich("perf.farm.even", { tier: "Gold" }).every((p) => !p.hl)).toBe(true);
  });
  it("só contra a média do elo", () => {
    const r = review({ reference: { tier: "GOLD", averages: avg, pageUrl: "" } });
    const base = { r, cat: "farm" as const, phases: [], xs: [], points: [], refPoints: [] };
    expect(headline({ ...base, lineBase: "opponent" })).toEqual([]);
    expect(headline({ ...base, lineBase: "reference", cat: null })).toEqual([]);
    expect(headline({ ...base, lineBase: "reference", r: { ...r, reference: null } })).toEqual([]);
  });
  it("economia: as fases, o total e a maior diferença", () => {
    const r = review({ reference: { tier: "GOLD", averages: avg, pageUrl: "" }, metrics: [metric({ id: "cs", mine: 200, reference: 150 })] });
    const phase = (p: "lane" | "mid", mine: number, reference: number) => ({ phase: p, from: 0, to: 1, name: "", m: metric({ mine, reference }) });
    const lines = headline({
      r, cat: "farm", lineBase: "reference", phases: [phase("lane", 100, 80), phase("mid", 50, 70)],
      xs: [0, 10, 20], points: [{ x: 0, y: 0 }, { x: 10, y: 90 }, { x: 20, y: 120 }], refPoints: [{ x: 0, y: 0 }, { x: 10, y: 70 }, { x: 20, y: 130 }],
    });
    expect(lines.map((l) => l.map((p) => p.text).join(""))).toEqual([
      "Your farming was above average in: Laning phase.",
      "It was below average in: Mid game.",
      "At 10 min, you had 20 more CS than the average.",
    ]);
  });
  it("combate: dano e mortes contra a média", () => {
    const r = review({
      reference: { tier: "GOLD", averages: avg, pageUrl: "" },
      metrics: [metric({ id: "damage", mine: 1300, reference: 1000 }), metric({ id: "deaths", mine: 9, reference: 5, lowerBetter: true })],
    });
    const lines = headline({ r, cat: "combat", lineBase: "reference", phases: [], xs: [], points: [], refPoints: [] });
    expect(lines).toHaveLength(2);
    expect(lines[0].find((p) => p.hl)?.text).toMatch(/^30/);
    expect(lines[1].map((p) => p.text).join("")).toMatch(/^You died 9 times, more than the average/);
  });
});
