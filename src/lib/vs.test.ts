// Seletor do confronto: inimigos visíveis primeiro, depois o resto, sem repetir nem o seu campeão.
import { describe, expect, it } from "vitest";
import type { Build } from "./types";
import { generalOf, vsOptions } from "./vs";

const c = (id: number, name: string) => ({ id, name, alias: name });
const ALL = [c(1, "Ahri"), c(2, "Brand"), c(3, "Cho'Gath"), c(4, "Darius"), c(5, "Ezreal")];

describe("vsOptions", () => {
  it("inimigos visíveis na ordem do cliente, depois o resto em ordem alfabética", () => {
    const o = vsOptions([4, 2], ALL, 3);
    expect(o.enemies.map((x) => x.id)).toEqual([4, 2]);
    expect(o.rest.map((x) => x.id)).toEqual([1, 5]);
  });
  it("o seu campeão não entra em nenhuma das listas", () => {
    const o = vsOptions([3, 1], ALL, 3);
    expect(o.enemies.map((x) => x.id)).toEqual([1]);
    expect(o.rest.some((x) => x.id === 3)).toBe(false);
  });
  it("sem inimigo visível, só o resto", () => {
    const o = vsOptions([], ALL, null);
    expect(o.enemies).toEqual([]);
    expect(o.rest).toHaveLength(5);
  });
  it("id repetido ou desconhecido não aparece", () => {
    const o = vsOptions([2, 2, 999], ALL, undefined);
    expect(o.enemies.map((x) => x.id)).toEqual([2]);
    expect(o.rest.map((x) => x.id)).toEqual([1, 3, 4, 5]);
  });
});

describe("generalOf", () => {
  const build = (slug: string, lane: string, vs: number | null, aram = false) =>
    ({ slug, lane, aram, vs: vs ? { championId: vs, lane, usualWr: 50 } : null }) as unknown as Build;
  it("sem confronto, o próprio build", () => {
    const b = build("chogath", "jungle", null);
    expect(generalOf(b, null)).toBe(b);
    expect(generalOf(b, build("talon", "middle", null))).toBe(b);
  });
  it("com confronto, o último geral do mesmo campeão, lane e modo", () => {
    const g = build("chogath", "jungle", null);
    expect(generalOf(build("chogath", "jungle", 234), g)).toBe(g);
  });
  it("com confronto, nada se o último geral é de outro campeão, lane ou modo", () => {
    const vs = build("chogath", "jungle", 234);
    expect(generalOf(vs, null)).toBeNull();
    expect(generalOf(vs, build("talon", "jungle", null))).toBeNull();
    expect(generalOf(vs, build("chogath", "top", null))).toBeNull();
    expect(generalOf(vs, build("chogath", "jungle", null, true))).toBeNull();
    expect(generalOf(vs, build("chogath", "jungle", 122))).toBeNull();
  });
  it("com confronto, os núcleos do geral que vêm nele, mesmo sem o último geral", () => {
    const general = { wr: 51, n: 9000, core: [{ ids: ["3068", "3047", "2502"], wr: 52, pr: 30, n: 2700 }], coreFit: [] };
    const vs = { ...build("chogath", "jungle", 234), wr: 47, n: 600, core: [], general } as Build;
    const g = generalOf(vs, build("talon", "jungle", null))!;
    expect(g.vs).toBeNull();
    expect([g.wr, g.n, g.core]).toEqual([51, 9000, general.core]);
    expect(g.slug).toBe("chogath");
  });
  it("sem build, nada", () => {
    expect(generalOf(null, build("chogath", "jungle", null))).toBeNull();
  });
});
