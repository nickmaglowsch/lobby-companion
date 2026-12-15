import { describe, expect, it } from "vitest";
import type { PickPart } from "./types";
import { addsKey, orderParts } from "./pickParts";

const part = (kind: PickPart["kind"], championId: number, lane: string, delta: number): PickPart => ({ kind, championId, lane, delta, wr: 50, n: 1000 });

describe("orderParts", () => {
  // Vindo do Rust: do maior efeito (em módulo) para o menor.
  const parts = [
    part("synergy", 99, "middle", 2.1),
    part("counter", 122, "top", -1.4),
    part("synergy", 412, "support", 0.9),
    part("counter", 157, "middle", 0.8),
    part("counter", 234, "jungle", -0.3),
  ];
  it("o confronto da sua lane vem primeiro, mesmo sendo o menor", () => {
    const o = orderParts(parts, "jungle");
    expect(o.map((p) => p.championId)).toEqual([234, 99, 122, 412, 157]);
    expect(o.slice(0, 4).some((p) => p.championId === 234)).toBe(true);
  });
  it("sinergia na sua lane não é confronto", () => {
    expect(orderParts(parts, "support").map((p) => p.championId)).toEqual([99, 122, 412, 157, 234]);
  });
  it("sem lane ou sem confronto, a ordem fica", () => {
    expect(orderParts(parts, null)).toEqual(parts);
    expect(orderParts(parts, "bottom")).toEqual(parts);
    expect(orderParts([], "jungle")).toEqual([]);
  });
  it("não mexe na lista original", () => {
    const copy = [...parts];
    orderParts(parts, "jungle");
    expect(parts).toEqual(copy);
  });
});

describe("addsKey", () => {
  it("só os tipos puros têm rótulo", () => {
    expect([addsKey("magic"), addsKey("physical"), addsKey("mixed"), addsKey(null), addsKey(undefined)]).toEqual([
      "pickSuggest.addsMagic", "pickSuggest.addsPhysical", null, null, null,
    ]);
  });
});
