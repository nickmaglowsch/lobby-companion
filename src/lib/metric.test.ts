// Métrica das sugestões e dos itens (`metric.ts`): a conta do WPA (a mesma de `metric::list_wpa`) e os textos.
import { describe, expect, it } from "vitest";
import { banExplain, banShort, comboWpa, gainText, itemLegend, itemsSub, itemWpa, listWpa, matchupWpa, METRICS, pickExplain, pickText, pp, scoreText } from "./metric";

const row = (wr: number, pr: number, n: number) => ({ wr, pr, n });

describe("listWpa", () => {
  it("item com o WR do campeão não acrescenta nada", () => {
    expect(listWpa([row(52, 10, 5000)], 52, false)[0]).toBeCloseTo(0, 10);
  });
  it("sem partidas, o item fica no WR do campeão (encolhido por completo)", () => {
    expect(listWpa([row(70, 10, 0)], 50, false)[0]).toBeCloseTo(0, 10);
  });
  it("encolhe para o WR do campeão: com 300 partidas, metade do caminho em logit", () => {
    const logit = (p: number) => Math.log(p / (1 - p));
    const half = 100 / (1 + Math.exp(-(logit(0.5) + logit(0.6)) / 2));
    expect(listWpa([row(60, 10, 300)], 50, false)[0]).toBeCloseTo(half - 50, 10);
  });
  it("mais amostra, mais perto do WR do item", () => {
    const [few, many] = [listWpa([row(56, 10, 100)], 50, false)[0], listWpa([row(56, 10, 100_000)], 50, false)[0]];
    expect(few).toBeGreaterThan(0);
    expect(many).toBeGreaterThan(few);
    expect(many).toBeLessThan(6);
    expect(many).toBeCloseTo(6, 0);
  });
  it("WR fora de 1–99% é preso (nada de infinito)", () => {
    const [w] = listWpa([row(100, 10, 1e9)], 50, false);
    expect(Number.isFinite(w)).toBe(true);
    expect(w).toBeCloseTo(49, 1);
    expect(Number.isFinite(listWpa([row(0, 10, 1e9)], 0, false)[0])).toBe(true);
  });
  it("um por partida: compara com o item típico da lista pelo pick rate", () => {
    const list = [row(54, 50, 1e9), row(50, 50, 1e9)];
    const [a, b] = listWpa(list, 52, true);
    // Base = média pelo pick rate (52): um ganha, o outro perde o mesmo tanto.
    expect(a).toBeCloseTo(2, 5);
    expect(b).toBeCloseTo(-2, 5);
  });
  it("um por partida: o que falta para 100% entra com o WR do campeão", () => {
    const [a] = listWpa([row(60, 25, 1e9)], 50, true);
    // Base = 0,25 × 60 + 0,75 × 50 = 52,5.
    expect(a).toBeCloseTo(7.5, 5);
  });
  it("um por partida: item único com 100% não ganha nada", () => {
    expect(listWpa([row(58, 100, 5000)], 50, true)[0]).toBeCloseTo(0, 10);
  });
  it("pick rate negativo conta como zero", () => {
    expect(listWpa([row(60, -10, 1e9)], 50, true)[0]).toBeCloseTo(10, 5);
  });
  it("lista vazia dá lista vazia", () => {
    expect(listWpa([], 50, true)).toEqual([]);
  });
});

describe("matchupWpa", () => {
  it("WR igual ao geral não muda nada", () => {
    expect(matchupWpa(52, 52, 5000)).toBeCloseTo(0, 10);
  });
  it("tem o sinal do WR contra o geral e encolhe com amostra pequena", () => {
    const [few, many] = [matchupWpa(52, 47, 100), matchupWpa(52, 47, 100_000)];
    expect(few).toBeLessThan(0);
    expect(many).toBeLessThan(few);
    expect(many).toBeCloseTo(-5, 0);
    expect(matchupWpa(50, 55, 300)).toBeGreaterThan(0);
  });
  it("sem partidas, nada", () => {
    expect(matchupWpa(50, 70, 0)).toBeCloseTo(0, 10);
  });
});

describe("itemWpa e comboWpa", () => {
  it("itemWpa devolve o WPA pelo id", () => {
    const m = itemWpa([{ id: 3084, wr: 52, pr: 30, n: 5000 }, { id: 3742, wr: 55, pr: 10, n: 5000 }], 52, false);
    expect([...m.keys()]).toEqual([3084, 3742]);
    expect(m.get(3084)).toBeCloseTo(0, 10);
    expect(m.get(3742)!).toBeGreaterThan(0);
  });
  it("comboWpa conta como um por partida", () => {
    const list = [{ ids: ["1"], wr: 54, pr: 50, n: 1e9 }, { ids: ["2"], wr: 50, pr: 50, n: 1e9 }];
    const [a, b] = comboWpa(list, 52);
    expect(a).toBeCloseTo(2, 5);
    expect(b).toBeCloseTo(-2, 5);
  });
});

describe("pp e scoreText", () => {
  it("pp mostra uma casa com sinal", () => {
    expect(pp(0.86)).toBe("+0.9");
    expect(pp(-0.44)).toBe("−0.4");
    expect(pp(2)).toBe("+2.0");
  });
  it("pp nunca mostra \"−0.0\"", () => {
    expect(pp(0.04)).toBe("+0.0");
    expect(pp(-0.04)).toBe("+0.0");
    expect(pp(0)).toBe("+0.0");
  });
  it("scoreText usa o WPA só na métrica WPA e quando ele existe", () => {
    expect(scoreText("wpa", 53.5, 0.8)).toBe("+0.8 pp");
    expect(scoreText("wpa", 53.5, undefined)).toBe("53.5%");
    expect(scoreText("wr", 53.5, 0.8)).toBe("53.5%");
  });
});

describe("textos da métrica", () => {
  it("gainText põe a unidade de cada métrica", () => {
    expect(gainText("wr", "+1.20")).toBe("+1.20 pts");
    expect(gainText("wpa", "+0.21")).toBe("+0.21 pp");
    expect(gainText(undefined, "+0.21")).toBe("+0.21 pp");
  });
  it("cada rodapé muda com a métrica", () => {
    expect(banExplain("wr", true)).not.toBe(banExplain("wpa", true));
    expect(banExplain("wr", true)).not.toBe(banExplain("wr", false));
    expect(banShort("wr")).not.toBe(banShort("wpa"));
    expect(pickExplain("wr")).not.toBe(pickExplain("wpa"));
    expect(itemsSub("wr")).toBe("WR · PR by build slot");
    expect(itemsSub("wpa")).toBe("WPA · PR by build slot");
  });
  it("legenda dos itens mostra a amostra mínima, com plural no WR", () => {
    expect(itemLegend("wr", 1)).toContain("fewer than 1 game.");
    expect(itemLegend("wr", 200)).toContain("fewer than 200 games.");
    expect(itemLegend("wpa", 200)).toContain("fewer than 200 games.");
  });
  it("nenhum texto fica com a chave crua", () => {
    for (const [m] of METRICS) {
      for (const s of [banExplain(m, true), banExplain(m, false), banShort(m), pickExplain(m), itemsSub(m), itemLegend(m, 5)]) {
        expect(s).not.toMatch(/^[\w]+\.[\w.]+$/);
        expect(s).not.toMatch(/\{\w+\}/);
      }
    }
  });
});

describe("pickText", () => {
  it("parcela até 100%; acima disso, a média de compras por partida", () => {
    expect(pickText(69.3)).toBe("69.3%");
    expect(pickText(100)).toBe("100.0%");
    expect(pickText(120.38)).toBe("×1.2");
    expect(pickText(219.55)).toBe("×2.2");
  });
});
