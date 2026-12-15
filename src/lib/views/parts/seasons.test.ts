// Temporadas da tela do elo (`seasons.ts`): lista, pontos de cada uma, pico, trechos sem registro e eixos.
import { afterEach, describe, expect, it, vi } from "vitest";
import type { ClientSeason, Home, LpGame, Rank, RankPoint } from "$lib/types";
import { mockHome } from "$lib/mockProfile";
import { rankPoints } from "./profile";
import { axisLeft, GAP, gaps, LADDERS, ladderShare, monthTicks, QUEUES, rankAxis, rankTip, seasonList, seasonName, seasonPeak, seasonPoints, tierColor, type EloPoint, type Season } from "./seasons";

const DAY = 86_400_000;
const T0 = new Date(2025, 5, 15, 12).getTime();

const rank = (tier: string, division: number, lp: number, wins = 0, losses = 0): Rank => ({ tier, division, lp, wins, losses });
const record = (t: number, r: Rank): RankPoint => ({ t, rank: r, points: rankPoints(r) });
const game = (t: number, queue: number, tier: string, division: number, lp: number, delta: number): LpGame => ({
  t, queue, champion: 31, win: delta > 0, lp: { tier, division, lp, delta },
});
const emptyClient: ClientSeason = { id: 0, end: 0, peak: {}, lastEnd: {}, lastPeak: {} };
const home = (over: Partial<Home>): Home => ({
  name: "Invocador", tag: "BR1", icon: 0, level: 1, ranks: {}, games: [], seasons: [], currentSeason: 0, season: emptyClient, lpGames: [], recurring: [], rule: null, ...over,
});
const season = (over: Partial<Season>): Season => ({ key: "x", id: 0, from: null, to: null, current: false, ...over });

describe("seasonName", () => {
  it("dá o ano (ou o split) pelo número do OP.GG", () => {
    expect(seasonName(season({ id: 6 }))).toBe("2016");
    expect(seasonName(season({ id: 31 }))).toBe("2025");
    expect(seasonName(season({ id: 33 }))).toBe("2026");
    expect(seasonName(season({ id: 21 }))).toBe("2023 split 1");
    expect(seasonName(season({ id: 23 }))).toBe("2023 split 2");
    expect(seasonName(season({ id: 29 }))).toBe("2024 split 3");
  });
  it("chama a passada que só o cliente conta de \"temporada passada\"", () => {
    expect(seasonName(season({ key: "last", client: emptyClient }))).toBe("Last season");
  });
  it("sem número, usa o ano do fim; fim em janeiro é do ano anterior", () => {
    expect(seasonName(season({ id: 99, to: new Date(2024, 0, 15).getTime() }))).toBe("2023");
    expect(seasonName(season({ id: 0, to: new Date(2024, 2, 15).getTime() }))).toBe("2024");
  });
  it("sem fim, usa o começo mais um mês (a atual que começou em dezembro já é do ano novo)", () => {
    expect(seasonName(season({ from: new Date(2025, 11, 10).getTime() }))).toBe("2026");
    expect(seasonName(season({ from: new Date(2025, 4, 10).getTime() }))).toBe("2025");
  });
  describe("sem datas", () => {
    afterEach(() => void vi.useRealTimers());
    it("usa o ano de hoje", () => {
      vi.useFakeTimers();
      vi.setSystemTime(new Date(2027, 6, 1));
      expect(seasonName(season({}))).toBe("2027");
    });
  });
});

describe("seasonList", () => {
  it("vai da atual para a mais velha, cada uma começando no fim da anterior", () => {
    const h = home({ seasons: [{ id: 31, end: 3000 }, { id: 27, end: 1000 }, { id: 29, end: 2000 }], currentSeason: 33 });
    expect(seasonList(h)).toEqual([
      { key: "now", id: 33, from: 3000, to: null, current: true },
      { key: "s31", id: 31, from: 2000, to: 3000, current: false },
      { key: "s29", id: 29, from: 1000, to: 2000, current: false },
      { key: "s27", id: 27, from: null, to: 1000, current: false },
    ]);
  });
  it("não muda a ordem da lista recebida", () => {
    const seasons = [{ id: 31, end: 3000 }, { id: 27, end: 1000 }];
    seasonList(home({ seasons }));
    expect(seasons).toEqual([{ id: 31, end: 3000 }, { id: 27, end: 1000 }]);
  });
  it("sem o número do OP.GG, a chave usa o fim", () => {
    expect(seasonList(home({ seasons: [{ id: 0, end: 1234 }] }))[1].key).toBe("s1234");
  });
  it("só com a atual quando não há nada das passadas", () => {
    expect(seasonList(home({}))).toEqual([{ key: "now", id: 0, from: null, to: null, current: true }]);
  });
  it("sem o OP.GG, mostra a passada que o cliente conta (se ele trouxe fim ou pico)", () => {
    const client: ClientSeason = { ...emptyClient, lastEnd: { solo: rank("GOLD", 2, 0) } };
    const list = seasonList(home({ season: client }));
    expect(list.map((s) => s.key)).toEqual(["now", "last"]);
    expect(list[1].client).toBe(client);
    // Com o OP.GG ela não aparece: as temporadas dele já contam.
    expect(seasonList(home({ season: client, seasons: [{ id: 31, end: 1 }] })).map((s) => s.key)).toEqual(["now", "s31"]);
  });
  it("funciona com o perfil de exemplo", () => {
    const list = seasonList(mockHome);
    expect(list[0].current).toBe(true);
    expect(list.filter((s) => s.current)).toHaveLength(1);
    for (let i = 1; i < list.length; i++) expect(list[i].to).toBe(list[i - 1].from);
  });
});

describe("seasonPoints", () => {
  const solo = (s: Season, h: Home) => seasonPoints(h, "solo", s);

  it("junta registros de elo e ranqueadas da fila, na ordem do tempo", () => {
    const h = home({
      ranks: { solo: [record(T0 + 2 * DAY, rank("GOLD", 2, 40, 10, 8)), record(T0, rank("GOLD", 3, 10))] },
      lpGames: [game(T0 + DAY, 420, "GOLD", 2, 20, 18), game(T0 + DAY, 440, "SILVER", 1, 0, 20)],
    });
    const p = solo(season({}), h);
    expect(p.map((x) => x.t)).toEqual([T0, T0 + DAY, T0 + 2 * DAY]);
    expect(p.map((x) => x.points)).toEqual([1310, 1420, 1440]);
    // Registro do OP.GG (sem vitórias e derrotas), ranqueada e elo do cliente.
    expect(p.map((x) => x.client)).toEqual([false, true, true]);
    expect(p[1]).toMatchObject({ delta: 18, champion: 31 });
    expect(p[0]).toMatchObject({ delta: null, champion: null });
  });
  it("usa a fila certa (flex = 440)", () => {
    const h = home({ lpGames: [game(T0, 420, "GOLD", 2, 20, 18), game(T0, 440, "SILVER", 1, 0, 20)] });
    expect(seasonPoints(h, "flex", season({})).map((x) => x.rank.tier)).toEqual(["SILVER"]);
  });
  it("ignora ranqueada sem elo no aviso", () => {
    const h = home({ lpGames: [game(T0, 420, "", 0, 0, 0)] });
    expect(solo(season({}), h)).toEqual([]);
  });
  it("só pega o que cai dentro da temporada (depois do fim da anterior, até o fim dela)", () => {
    const h = home({ ranks: { solo: [T0, T0 + DAY, T0 + 2 * DAY, T0 + 3 * DAY].map((t, i) => record(t, rank("GOLD", 4, i * 10))) } });
    expect(solo(season({ from: T0, to: T0 + 2 * DAY }), h).map((x) => x.t)).toEqual([T0 + DAY, T0 + 2 * DAY]);
    expect(solo(season({ from: T0 + 2 * DAY }), h).map((x) => x.t)).toEqual([T0 + 3 * DAY]);
  });
  it("junta elos iguais seguidos num ponto, ficando com o da partida (que tem o ganho)", () => {
    const h = home({
      ranks: { solo: [record(T0, rank("GOLD", 2, 20)), record(T0 + 2 * DAY, rank("GOLD", 2, 20))] },
      lpGames: [game(T0 + DAY, 420, "GOLD", 2, 20, 21)],
    });
    const p = solo(season({}), h);
    expect(p).toHaveLength(1);
    expect(p[0]).toMatchObject({ t: T0 + DAY, delta: 21 });
  });
  it("não junta elos iguais que não estão em seguida", () => {
    const pts = [rank("GOLD", 2, 20), rank("GOLD", 1, 0), rank("GOLD", 2, 20)].map((r, i) => record(T0 + i * DAY, r));
    expect(solo(season({}), home({ ranks: { solo: pts } }))).toHaveLength(3);
  });
  it("a passada que só o cliente conta não tem pontos", () => {
    const h = home({ ranks: { solo: [record(T0, rank("GOLD", 2, 20))] } });
    expect(solo(season({ client: emptyClient }), h)).toEqual([]);
  });
  it("sem registros da fila, não tem pontos", () => {
    expect(solo(season({}), home({}))).toEqual([]);
  });
});

const point = (t: number, points: number, r: Rank = rank("GOLD", 2, 0)): EloPoint => ({ t, rank: r, points, delta: null, champion: null, client: true });

describe("seasonPeak", () => {
  it("é o maior ponto, com PdL e data", () => {
    const best = rank("GOLD", 1, 50);
    const p = [point(1, 1300), point(2, rankPoints(best), best), point(3, 1400)];
    expect(seasonPeak(p, undefined)).toEqual({ rank: best, lp: true, t: 2 });
  });
  it("no empate fica o primeiro", () => {
    expect(seasonPeak([point(1, 1400), point(2, 1400)], undefined)?.t).toBe(1);
  });
  it("vale o pico do cliente (sem PdL nem data) se for de uma divisão acima", () => {
    const client = rank("PLATINUM", 4, 0, 30, 20);
    const got = seasonPeak([point(1, 1580, rank("GOLD", 1, 80))], client);
    expect(got).toEqual({ rank: { ...client, lp: 0 }, lp: false, t: null });
  });
  it("na mesma divisão, fica o ponto (que tem PdL)", () => {
    const best = rank("GOLD", 1, 80);
    expect(seasonPeak([point(1, 1580, best)], rank("GOLD", 1, 0))).toEqual({ rank: best, lp: true, t: 1 });
  });
  it("sem pontos, é o do cliente ou nada", () => {
    expect(seasonPeak([], undefined)).toBeNull();
    expect(seasonPeak([], rank("SILVER", 2, 0))?.lp).toBe(false);
  });
});

describe("gaps", () => {
  it("marca o trecho com mais de 10 dias sem registro", () => {
    const p = [point(0, 0), point(GAP, 0), point(GAP + GAP + 1, 0), point(GAP * 2 + 2, 0)];
    expect(gaps(p)).toEqual([false, false, true, false]);
  });
  it("o primeiro ponto nunca é tracejado", () => {
    expect(gaps([])).toEqual([]);
    expect(gaps([point(5, 0)])).toEqual([false]);
  });
});

describe("rankAxis", () => {
  it("vai de divisão inteira a divisão inteira com folga", () => {
    const a = rankAxis([1450]);
    expect([a.low, a.high]).toEqual([1400, 1500]);
    expect(a.ticks.map((x) => x.label)).toEqual(["G2", "G1"]);
    expect(a.ticks[0].color).toBe("var(--rank-gold, var(--rank-iron))");
  });
  it("põe folga quando o valor encosta na divisão", () => {
    const a = rankAxis([1400, 1500]);
    expect([a.low, a.high]).toEqual([1300, 1600]);
  });
  it("não passa do Ferro IV, 0 PdL", () => {
    expect(rankAxis([5]).low).toBe(0);
  });
  it("com muitas divisões, pula de 100 em 100 até caber no máximo de rótulos", () => {
    const a = rankAxis([0, 2800], 4);
    expect(a.ticks.length).toBeLessThanOrEqual(5);
    for (const t of a.ticks) {
      expect(t.y % 100).toBe(0);
      expect(t.y).toBeGreaterThanOrEqual(a.low);
      expect(t.y).toBeLessThanOrEqual(a.high);
    }
  });
});

describe("monthTicks", () => {
  const short = (d: Date) => new Intl.DateTimeFormat("en-US", { month: "short" }).format(d);
  const long = (d: Date) => new Intl.DateTimeFormat("en-US", { month: "short", year: "numeric" }).format(d);

  it("um rótulo no dia 1 de cada mês; o primeiro com o ano", () => {
    const from = new Date(2025, 0, 10).getTime();
    const to = new Date(2025, 3, 20).getTime();
    const months = [new Date(2025, 1, 1), new Date(2025, 2, 1), new Date(2025, 3, 1)];
    expect(monthTicks(from, to)).toEqual([
      { x: months[0].getTime(), label: long(months[0]) },
      { x: months[1].getTime(), label: short(months[1]) },
      { x: months[2].getTime(), label: short(months[2]) },
    ]);
  });
  it("janeiro também leva o ano", () => {
    const ticks = monthTicks(new Date(2024, 10, 10).getTime(), new Date(2025, 2, 20).getTime());
    const jan = new Date(2025, 0, 1);
    expect(ticks.find((x) => x.x === jan.getTime())?.label).toBe(long(jan));
  });
  it("nada muito perto das pontas", () => {
    const from = new Date(2025, 0, 31, 12).getTime();
    const to = new Date(2025, 2, 2).getTime();
    // 1º de fevereiro fica a 12 h do começo e 1º de março a 1 dia do fim (menos de 4% de ~29 dias): saem.
    expect(monthTicks(from, to)).toEqual([]);
  });
  it("com muitos meses, um rótulo a cada 2 ou 3", () => {
    const from = new Date(2023, 0, 15).getTime();
    expect(monthTicks(from, new Date(2023, 10, 15).getTime()).length).toBeLessThanOrEqual(5); // 10 meses: a cada 2
    expect(monthTicks(from, new Date(2024, 11, 15).getTime()).length).toBeLessThanOrEqual(8); // 23 meses: a cada 3
  });
});

describe("ladderShare e tierColor", () => {
  it("vai de 2% a 100% entre o Ferro IV e o Mestre", () => {
    expect(ladderShare(0)).toBe(0.02);
    expect(ladderShare(1400)).toBe(0.5);
    expect(ladderShare(2800)).toBe(1);
    expect(ladderShare(5000)).toBe(1);
  });
  it("usa a cor do elo, com o Ferro de reserva", () => {
    expect(tierColor("EMERALD")).toBe("var(--rank-emerald, var(--rank-iron))");
  });
});

describe("filas", () => {
  it("solo e flex, cada uma com a fila do cliente", () => {
    expect(LADDERS.map((l) => QUEUES[l])).toEqual([420, 440]);
  });
});

describe("rankTip", () => {
  const p = (over: Partial<EloPoint>): EloPoint => ({ t: T0, rank: { tier: "GOLD", division: 2, lp: 40 }, points: 0, delta: null, champion: null, client: true, ...over });
  const name = (id: number) => (id === 31 ? "Cho'Gath" : "?");
  it("o elo, os PdL e o dia; de uma ranqueada, o campeão e o ganho na frente", () => {
    const plain = rankTip(p({}), name);
    expect(plain).toMatch(/^Gold II · 40 LP · /);
    expect(rankTip(p({ delta: 18, champion: 31 }), name)).toBe(`Cho'Gath +18 LP · ${plain}`);
    expect(rankTip(p({ delta: -15 }), name)).toBe(`−15 LP · ${plain}`);
  });
  it("registro do OP.GG leva a fonte no fim", () => {
    expect(rankTip(p({ client: false }), name)).toMatch(/ · OP\.GG$/);
  });
});

describe("axisLeft", () => {
  afterEach(() => void vi.unstubAllGlobals());
  it("o maior nome do eixo mais 10 px, no mínimo 24", () => {
    const width = new Map([["Gold", 30], ["Platinum IV", 62]]);
    vi.stubGlobal("getComputedStyle", () => ({ getPropertyValue: () => "" }));
    vi.stubGlobal("document", {
      documentElement: {},
      createElement: () => ({ getContext: () => ({ font: "", measureText: (s: string) => ({ width: width.get(s) ?? 0 }) }) }),
    });
    expect(axisLeft([{ label: "Gold" }, { label: "Platinum IV" }])).toBe(72);
    expect(axisLeft([{ label: "x" }])).toBe(24);
  });
});
