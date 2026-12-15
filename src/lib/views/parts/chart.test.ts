import { describe, expect, it } from "vitest";
import { minuteTicks, niceStep, rungs } from "./chart";

describe("minuteTicks", () => {
  it("de 5 em 5, a mais de `margin` do fim", () => {
    expect(minuteTicks(16, { margin: 1 })).toEqual([5, 10]);
    expect(minuteTicks(16.5, { margin: 1 })).toEqual([5, 10, 15]);
    expect(minuteTicks(5.9, { margin: 1 })).toEqual([]);
  });
  it("em ms, com a última a exatamente `margin` do fim só com `inclusive`", () => {
    const ms = 60_000;
    expect(minuteTicks(21 * ms, { unit: ms, margin: ms })).toEqual([5, 10, 15]);
    expect(minuteTicks(20.5 * ms, { unit: ms, margin: ms / 2 })).toEqual([5, 10, 15]);
    expect(minuteTicks(20.5 * ms, { unit: ms, margin: ms / 2, inclusive: true })).toEqual([5, 10, 15, 20]);
    expect(minuteTicks(0, { unit: ms })).toEqual([]);
  });
});

describe("niceStep", () => {
  const ladder = [{ step: 1000, upTo: 2500 }, { step: 2000, upTo: 6000 }, { step: 5000, upTo: 12000 }];
  it("o primeiro degrau que comporta o valor, senão o de cima", () => {
    expect(niceStep(2500, ladder, 10000)).toBe(1000);
    expect(niceStep(2501, ladder, 10000)).toBe(2000);
    expect(niceStep(12000, ladder, 10000)).toBe(5000);
    expect(niceStep(12001, ladder, 10000)).toBe(10000);
  });
  it("rungs: cada passo vale até `ticks` marcas", () => {
    expect(rungs([25, 50], 5)).toEqual([{ step: 25, upTo: 125 }, { step: 50, upTo: 250 }]);
    expect(niceStep(126, rungs([25, 50, 100], 5), 200)).toBe(50);
    expect(niceStep(9999, rungs([25, 50, 100], 5), 200)).toBe(200);
  });
});
