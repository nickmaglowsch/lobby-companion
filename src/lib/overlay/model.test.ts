// Contas do overlay (`model.ts`). Configurações do `mock.ts`; números inventados.
import { describe, expect, it } from "vitest";
import { mockSettings } from "$lib/mock";
import type { CustomWidget } from "$lib/theme/schema";
import type { OverlaySettings, Rank, ScoutRow } from "$lib/types";
import { bars, DEFAULT_POS, graphPaths, rankName, short, soloRecord, whole, widgetPos, widgetSize, wrColor, type Look } from "./model";

const settings = (over: Partial<OverlaySettings> = {}): OverlaySettings => ({ ...mockSettings.overlay, sizes: {}, ...over });
const custom = (id: string, pos: [number, number] | null): CustomWidget => ({ id, when: "always", pos, style: {}, node: { type: "text" } });
const look = (over: Partial<Look> = {}): Look => ({ widgets: {}, custom: [], ...over });

describe("widgetPos", () => {
  it("arrastada nesta sessão > salva > a do tema > a de fábrica", () => {
    const theme = look({ widgets: { cs: { pos: [0.3, 0.3] } } });
    const s = settings({ csPos: [0.2, 0.2] });
    expect(widgetPos("cs", { cs: [0.1, 0.1] }, s, theme)).toEqual([0.1, 0.1]);
    expect(widgetPos("cs", {}, s, theme)).toEqual([0.2, 0.2]);
    expect(widgetPos("cs", {}, settings(), theme)).toEqual([0.3, 0.3]);
    expect(widgetPos("cs", {}, settings(), look())).toEqual(DEFAULT_POS.cs);
    expect(widgetPos("cs", {}, undefined, look())).toEqual(DEFAULT_POS.cs);
  });
  it("o gráfico e as janelinhas próprias só têm a do tema (ou nenhuma)", () => {
    expect(widgetPos("graph", {}, settings(), look())).toBeNull();
    expect(widgetPos("graph", {}, settings(), look({ widgets: { graph: { pos: [0.5, 0.6] } } }))).toEqual([0.5, 0.6]);
    const theme = look({ custom: [custom("a", [0.4, 0.4]), custom("b", null)] });
    expect(widgetPos("custom:a", {}, settings(), theme)).toEqual([0.4, 0.4]);
    expect(widgetPos("custom:b", {}, settings(), theme)).toBeNull();
    expect(widgetPos("custom:b", { "custom:b": [0.7, 0.7] }, settings(), theme)).toEqual([0.7, 0.7]);
  });
});

describe("widgetSize", () => {
  it("o mudado nesta sessão, senão o salvo (fora do estúdio), senão 1", () => {
    const s = settings({ sizes: { cs: 1.4 } });
    expect(widgetSize("cs", { cs: 0.8 }, s, false)).toBe(0.8);
    expect(widgetSize("cs", {}, s, false)).toBe(1.4);
    expect(widgetSize("cs", {}, s, true)).toBe(1);
    expect(widgetSize("item", {}, s, false)).toBe(1);
    expect(widgetSize("graph", {}, s, false)).toBe(1);
    expect(widgetSize("cs", {}, undefined, false)).toBe(1);
  });
});

describe("gráfico do ouro", () => {
  it("sem pontos, linha e área vazias e a escala mínima", () => {
    expect(graphPaths([], 100, 50)).toEqual({ line: "", area: "", top: 1000, mid: 25 });
    expect(bars([], 100, 50)).toEqual([]);
  });
  it("x pelo tempo, y simétrico pelo maior valor", () => {
    const p = graphPaths([[0, 0], [60, 2000], [120, -1000]], 120, 50);
    expect(p.top).toBe(2000);
    expect(p.line).toBe("M0.0,25.0 L60.0,6.0 L120.0,34.5");
    expect(p.area).toBe("M0.0,25.0 L60.0,6.0 L120.0,34.5 L120.0,25 L0.0,25 Z");
  });
  it("barras: até 40, a última de cada trecho, para cima quando o seu time está na frente", () => {
    const points: [number, number][] = Array.from({ length: 100 }, (_, i) => [i * 60, i % 2 ? 500 : -500]);
    const b = bars(points, 400, 50);
    expect(b).toHaveLength(40);
    expect(b[0]).toEqual({ x: 1.5, y: 15.5, w: 7, h: 9.5, ally: true });
    expect(b[2]).toEqual({ x: 21.5, y: 25, w: 7, h: 9.5, ally: false });
    expect(bars([[0, 1000]], 10, 50)).toEqual([{ x: 1.5, y: 6, w: 7, h: 19, ally: true }]);
  });
});

describe("scout", () => {
  const rank = (tier: string, division: number, lp = 0, wins = 0, losses = 0): Rank => ({ tier, division, lp, wins, losses });
  it("rankName: sigla com a divisão, ou com os PdL de Mestre para cima", () => {
    expect(rankName(rank("EMERALD", 2))).toBe("E2");
    expect(rankName(rank("GRANDMASTER", 0, 120))).toBe("GM 120");
    expect(rankName(rank("UNKNOWN", 3))).toBe("U3");
  });
  it("whole e short", () => {
    expect(whole(2, 3)).toBe("67%");
    expect(short(830)).toBe("830");
    expect(short(45_400)).toBe("45k");
    expect(short(1_250_000)).toBe("1.3M");
  });
  it("wrColor: só com amostra; 55% para cima é bom, 45% para baixo é ruim", () => {
    expect(wrColor(3, 3, 4)).toBe("");
    expect(wrColor(20, 11, 4)).toBe("good");
    expect(wrColor(20, 9, 4)).toBe("bad");
    expect(wrColor(20, 10, 4)).toBe("");
  });
  it("soloRecord: o do OP.GG, senão o do cliente com derrotas", () => {
    const row = { season: null } as ScoutRow;
    expect(soloRecord({ ...row, season: { solo: [10, 5], champion: null } }, rank("GOLD", 1, 0, 1, 1))).toEqual([10, 5]);
    expect(soloRecord(row, rank("GOLD", 1, 0, 7, 3))).toEqual([7, 3]);
    expect(soloRecord(row, rank("GOLD", 1, 0, 7, 0))).toBeNull();
  });
});
