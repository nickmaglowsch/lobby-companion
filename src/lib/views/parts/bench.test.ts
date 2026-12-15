// Banco do ARAM (`bench.ts`).
import { describe, expect, it } from "vitest";
import type { BenchOption } from "$lib/types";
import { benchDiff, benchOnBuild, diffTone, stepDone } from "./bench";

const opt = (championId: number, wr: number | null, mine = false): BenchOption =>
  ({ championId, mine, wr, games: wr === null ? 0 : 1000, combos: 0, strong: false });

describe("benchDiff", () => {
  const list = [opt(1, 53.6), opt(2, 52.3, true), opt(3, 51.9), opt(4, 50.8)];
  it("pontos para o seu campeão, arredondados como o WR", () => {
    expect(benchDiff(list[0], list)).toBe(1.3);
    expect(benchDiff(list[2], list)).toBe(-0.4);
    expect(benchDiff(list[3], list)).toBe(-1.5);
  });
  it("o seu, quem não tem WR e um banco sem o seu ficam sem", () => {
    expect(benchDiff(list[1], list)).toBeNull();
    expect(benchDiff(opt(5, null), list)).toBeNull();
    expect(benchDiff(list[0], [list[0], list[2]])).toBeNull();
    const mayhem = [opt(1, null, true), opt(2, null)];
    expect(benchDiff(mayhem[1], mayhem)).toBeNull();
  });
});

describe("diffTone", () => {
  it("cor só a partir de 1 ponto, para os dois lados", () => {
    expect(diffTone(1.3)).toBe("up");
    expect(diffTone(1)).toBe("up");
    expect(diffTone(-1)).toBe("down");
    expect(diffTone(0.9)).toBeNull();
    expect(diffTone(-0.4)).toBeNull();
    expect(diffTone(null)).toBeNull();
  });
});

describe("benchOnBuild", () => {
  it("só no ARAM, na seleção e com banco", () => {
    expect(benchOnBuild("aram", true, 3)).toBe(true);
    expect(benchOnBuild("aram", false, 3)).toBe(false);
    expect(benchOnBuild("aram", true, 0)).toBe(false);
    expect(benchOnBuild("rift", true, 3)).toBe(false);
    expect(benchOnBuild("mayhem", true, 3)).toBe(false);
    expect(benchOnBuild(undefined, true, 3)).toBe(false);
  });
});

describe("stepDone", () => {
  it("no Rift, o passo antes do atual fica feito", () => {
    expect(stepDone("bans", 0, 2, false, true)).toBe(true);
    expect(stepDone("picks", 1, 2, false, true)).toBe(true);
    expect(stepDone("build", 2, 2, false, true)).toBe(false);
  });
  it("no ARAM, o banco não fica feito enquanto dá para trocar", () => {
    expect(stepDone("picks", 0, 1, true, true)).toBe(false);
    expect(stepDone("picks", 0, 1, true, false)).toBe(true);
  });
});
