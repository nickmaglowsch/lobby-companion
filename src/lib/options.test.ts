// Listas de filtros (`options.ts`), com os nomes do `en.json`.
import { describe, expect, it } from "vitest";
import { patches, regions, tiers } from "./options";

describe("filtros", () => {
  it("elos, regiões e períodos têm nome traduzido", () => {
    expect(tiers().map(([v]) => v)).toEqual(["emerald_plus", "platinum_plus", "gold_plus", "diamond_plus", "d2_plus", "master_plus", "all"]);
    expect(tiers()[0][1]).toBe("Emerald+");
    expect(regions()[0]).toEqual(["all", "Global"]);
    expect(patches()).toEqual([["", "Current patch"], ["7", "Last 7 days"], ["30", "Last 30 days"]]);
    for (const [, name] of [...tiers(), ...regions(), ...patches()]) expect(name).not.toMatch(/^\w+\.\w+/);
  });
});
