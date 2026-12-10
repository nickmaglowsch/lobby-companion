import { describe, expect, it } from "vitest";
import type { GamePlan, HistoryPlan } from "$lib/api";
import { insightRequest, ownPlanLines, phaseDiff, phaseScale, recordTone, tone, verdictKey } from "./insights";

const settings = { gamePlan: true, matchupHistory: true, ownPlan: true, tier: "emerald_plus", region: "all", patch: "" } as const;
const base = { inChampSelect: true, mode: "rift" as const, allies: [31, 99], enemies: [234], championId: 31, lane: "jungle", settings };
const plan = (o: Partial<GamePlan> = {}): GamePlan => ({
  allies: [2, 0, -1], enemies: [-1, null, 1], allyCount: 2, enemyCount: 1, best: "early", worst: null, preliminary: false, allyTanks: 1, enemyTanks: 0, ...o,
});

describe("insightRequest", () => {
  it("pede os três na seleção do Rift", () => {
    expect(insightRequest(base)).toMatchObject({ plan: true, matchups: true, own: true });
  });
  it("nada fora da seleção, fora do Rift ou sem configurações", () => {
    for (const o of [{ inChampSelect: false }, { mode: "aram" as const }, { mode: "mayhem" as const }, { mode: "other" as const }, { settings: null }]) {
      expect(insightRequest({ ...base, ...o })).toMatchObject({ plan: false, matchups: false, own: false });
    }
  });
  it("sem inimigo, só o seu plano (é só das suas partidas)", () => {
    expect(insightRequest({ ...base, enemies: [] })).toMatchObject({ plan: false, matchups: false, own: true });
    expect(insightRequest({ ...base, enemies: [], allies: [], championId: 0, lane: null })).toMatchObject({ own: true });
  });
  it("cada um segue a sua opção; o plano precisa de aliado", () => {
    expect(insightRequest({ ...base, settings: { ...settings, gamePlan: false } })).toMatchObject({ plan: false, matchups: true });
    expect(insightRequest({ ...base, settings: { ...settings, matchupHistory: false } })).toMatchObject({ plan: true, matchups: false });
    expect(insightRequest({ ...base, allies: [] })).toMatchObject({ plan: false, matchups: true });
    expect(insightRequest({ ...base, settings: { ...settings, ownPlan: false } })).toMatchObject({ plan: true, matchups: true, own: false });
  });
  it("a chave muda com os campeões, o seu campeão e os filtros, e só com eles", () => {
    const k = insightRequest(base).key;
    expect(insightRequest({ ...base }).key).toBe(k);
    expect(insightRequest({ ...base, enemies: [234, 876] }).key).not.toBe(k);
    expect(insightRequest({ ...base, championId: 32 }).key).not.toBe(k);
    expect(insightRequest({ ...base, settings: { ...settings, tier: "gold_plus" } }).key).not.toBe(k);
    expect(insightRequest({ ...base, settings: { ...settings, ownPlan: false } }).key).not.toBe(k);
  });
  it("a sua posição muda a chave só com o seu plano ligado", () => {
    const k = insightRequest(base).key;
    expect(insightRequest({ ...base, lane: "top" }).key).not.toBe(k);
    expect(insightRequest({ ...base, lane: null }).key).not.toBe(k);
    const off = { ...base, settings: { ...settings, ownPlan: false } };
    expect(insightRequest({ ...off, lane: "top" }).key).toBe(insightRequest(off).key);
  });
});

describe("plano", () => {
  it("diferença por fase, null sem dado de um dos lados", () => {
    expect([0, 1, 2].map((i) => phaseDiff(plan(), i))).toEqual([3, null, -2]);
    expect(phaseDiff(null, 0)).toBeNull();
  });
  it("escala pela maior diferença, no mínimo 2", () => {
    expect(phaseScale(plan())).toBe(3);
    expect(phaseScale(plan({ allies: [0.5, 0, 0], enemies: [0, 0, 0] }))).toBe(2);
  });
  it("texto: melhor fase, senão a pior, senão parelho", () => {
    expect(verdictKey(plan())).toBe("plan.best.early");
    expect(verdictKey(plan({ best: null, worst: "late" }))).toBe("plan.worst.late");
    expect(verdictKey(plan({ best: null }))).toBe("plan.even");
  });
  it("com poucos campeões, preliminar em vez de conselho", () => {
    expect(verdictKey(plan({ preliminary: true, best: null, worst: null }))).toBe("plan.preliminary");
  });
});

describe("cores", () => {
  it("tom pela unidade", () => {
    expect([tone(null), tone(0.5), tone(1), tone(-1.2)]).toEqual(["", "", "up", "down"]);
  });
  it("retrospecto", () => {
    expect([recordTone({ wins: 3, games: 5 }), recordTone({ wins: 2, games: 5 }), recordTone({ wins: 1, games: 2 })]).toEqual(["up", "down", ""]);
  });
});

describe("seu plano", () => {
  const habit = (id: string, games: number, fixed = false) => ({ id, games, total: 20, fixed });
  const own = (o: Partial<HistoryPlan> = {}): HistoryPlan => ({
    lane: "jungle", games: 20, deaths: 90,
    habits: [habit("earlyDeaths", 9), habit("caught", 6), habit("laneGold", 5), habit("laneCs", 7, true)],
    riskWindow: { from: 270, to: 390, deaths: 7, early: 15 },
    hotspot: { key: "river", n: 31, total: 90 },
    cause: { key: "ganked", n: 30, total: 90 },
    tag: null,
    champion: { id: 31, games: 7, wins: 4 },
    ...o,
  });
  const kinds = (p: HistoryPlan, compact = false) => ownPlanLines(p, compact).map((l) => (l.kind === "rule" || l.kind === "fixed" ? `${l.kind}:${l.habit.id}` : l.kind));

  it("até 2 regras atuais na ordem do backend, depois os corrigidos e os números", () => {
    expect(kinds(own())).toEqual(["rule:earlyDeaths", "rule:caught", "fixed:laneCs", "risk", "hotspot", "cause"]);
  });
  it("compacto: uma regra e o primeiro número", () => {
    expect(kinds(own(), true)).toEqual(["rule:earlyDeaths", "risk"]);
    expect(kinds(own({ riskWindow: null }), true)).toEqual(["rule:earlyDeaths", "hotspot"]);
  });
  it("compacto sem hábito atual: o corrigido no lugar", () => {
    expect(kinds(own({ habits: [habit("laneCs", 7, true)] }), true)).toEqual(["fixed:laneCs", "risk"]);
  });
  it("o que falta não aparece", () => {
    expect(kinds(own({ habits: [], riskWindow: null, cause: null }))).toEqual(["hotspot"]);
    expect(kinds(own({ habits: [], riskWindow: null, hotspot: null, cause: null }))).toEqual([]);
  });
  it("hábito sem regra conhecida fica de fora", () => {
    expect(kinds(own({ habits: [habit("vision", 12), habit("caught", 6)] }))).toEqual(["rule:caught", "risk", "hotspot", "cause"]);
  });
  it("com menos de 5 partidas, nada (a linha neutra é da janela)", () => {
    expect(ownPlanLines(own({ games: 4 }), false)).toEqual([]);
    expect(ownPlanLines(own({ games: 5 }), false).length).toBeGreaterThan(0);
  });
  it("a causa (etiqueta) vem antes do tipo de morte e, com os quatro números, o tipo sai", () => {
    const tag = { key: "greedy" as const, n: 12, total: 60 };
    expect(kinds(own({ tag }))).toEqual(["rule:earlyDeaths", "rule:caught", "fixed:laneCs", "risk", "hotspot", "tag"]);
    expect(kinds(own({ tag, riskWindow: null }))).toEqual(["rule:earlyDeaths", "rule:caught", "fixed:laneCs", "hotspot", "tag", "cause"]);
    expect(kinds(own({ tag, riskWindow: null, hotspot: null }), true)).toEqual(["rule:earlyDeaths", "tag"]);
    expect(ownPlanLines(own({ tag, riskWindow: null, hotspot: null }), false).find((l) => l.kind === "tag")).toEqual({ kind: "tag", ...tag });
  });
  it("a janela de risco leva os números do backend", () => {
    expect(ownPlanLines(own(), false).find((l) => l.kind === "risk")).toEqual({ kind: "risk", from: 270, to: 390, deaths: 7, early: 15 });
  });
});
