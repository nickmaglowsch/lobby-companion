import { describe, expect, it } from "vitest";
import type { GamePlan } from "$lib/api";
import { insightRequest, phaseDiff, phaseScale, recordTone, tone, verdictKey } from "./insights";

const settings = { gamePlan: true, matchupHistory: true, tier: "emerald_plus", region: "all", patch: "" } as const;
const base = { inChampSelect: true, mode: "rift" as const, allies: [31, 99], enemies: [234], championId: 31, settings };
const plan = (o: Partial<GamePlan> = {}): GamePlan => ({
  allies: [2, 0, -1], enemies: [-1, null, 1], allyCount: 2, enemyCount: 1, best: "early", worst: null, preliminary: false, allyTanks: 1, enemyTanks: 0, ...o,
});

describe("insightRequest", () => {
  it("pede os dois na seleção do Rift", () => {
    expect(insightRequest(base)).toMatchObject({ plan: true, matchups: true });
  });
  it("nada fora da seleção, fora do Rift ou sem inimigo", () => {
    for (const o of [{ inChampSelect: false }, { mode: "aram" as const }, { mode: "mayhem" as const }, { mode: "other" as const }, { enemies: [] }, { settings: null }]) {
      expect(insightRequest({ ...base, ...o })).toMatchObject({ plan: false, matchups: false });
    }
  });
  it("cada um segue a sua opção; o plano precisa de aliado", () => {
    expect(insightRequest({ ...base, settings: { ...settings, gamePlan: false } })).toMatchObject({ plan: false, matchups: true });
    expect(insightRequest({ ...base, settings: { ...settings, matchupHistory: false } })).toMatchObject({ plan: true, matchups: false });
    expect(insightRequest({ ...base, allies: [] })).toMatchObject({ plan: false, matchups: true });
  });
  it("a chave muda com os campeões, o seu campeão e os filtros, e só com eles", () => {
    const k = insightRequest(base).key;
    expect(insightRequest({ ...base }).key).toBe(k);
    expect(insightRequest({ ...base, enemies: [234, 876] }).key).not.toBe(k);
    expect(insightRequest({ ...base, championId: 32 }).key).not.toBe(k);
    expect(insightRequest({ ...base, settings: { ...settings, tier: "gold_plus" } }).key).not.toBe(k);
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
