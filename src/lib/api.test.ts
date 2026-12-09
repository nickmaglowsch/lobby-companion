// Regras puras de `api.ts`: amostra mínima, itens do conjunto (as mesmas de `import/itemset.rs`),
// runas próprias e listas de filtros. Itens e runas do `mock.ts`; números inventados.
import { afterEach, describe, expect, it, vi } from "vitest";
import {
  championIcon, championSplash, chosenCore, coreOptions, coreSets, firstBack, icon, itemHas, minGamesFor, ownRuneSet, patches, perkStat,
  regions, runeDiffs, runeTrees, situationalItems, slotItems, tiers, winRuneSet, bestSkillPath,
  type Build, type Combo, type CoreFit, type CoreSet, type ItemStat, type OwnPage, type RuneSet, type RuneStats,
} from "./api";
import { mockAssets } from "./mock";

const A = mockAssets;
const it_ = (id: number, n = 500, wr = 50, pr = 10): ItemStat => ({ id, wr, pr, n });
const combo = (ids: number[], n: number, wr = 50, pr = 10): Combo => ({ ids: ids.map(String), wr, pr, n });
const build = (over: Partial<Build> = {}): Build => ({
  slug: "chogath", lane: "jungle", aram: false, patch: "16.23", wr: 50, pr: 5, br: 1, n: 50_000, rank: null, rankTotal: null,
  runesPick: null, runesWin: null, spells: [], skillPriority: [], skillOrder: null, startSets: [], boots: [], slots: [], lanes: [],
  vs: null, core: [], winningItems: [], earlyItems: [], skill6: [], skill10: [], runeStats: null, trend: null, damage: null, ...over,
});
const ids = (list: { id: number }[]) => list.map((x) => x.id);

describe("minGamesFor", () => {
  it("sem confronto, vale a configuração", () => {
    expect(minGamesFor(build({ n: 100 }), 200)).toBe(200);
  });
  it("no confronto, o corte acompanha a amostra (5%, no mínimo 10, no máximo a configuração)", () => {
    const vs = { championId: 14, lane: "jungle", usualWr: 50 };
    expect(minGamesFor(build({ vs, n: 10_000 }), 200)).toBe(200);
    expect(minGamesFor(build({ vs, n: 1000 }), 200)).toBe(50);
    expect(minGamesFor(build({ vs, n: 100 }), 200)).toBe(10);
    expect(minGamesFor(build({ vs, n: 1000 }), 5)).toBe(5);
  });
});

describe("itemHas", () => {
  it("confere a categoria do item do cliente", () => {
    expect(itemHas(A, 3047, "Boots")).toBe(true);
    expect(itemHas(A, 3047, "Armor")).toBe(true);
    expect(itemHas(A, 3084, "Boots")).toBe(false);
  });
  it("é falso sem os dados ou com item desconhecido", () => {
    expect(itemHas(null, 3047, "Boots")).toBe(false);
    expect(itemHas(A, 9999, "Boots")).toBe(false);
  });
});

const fit = (over: Partial<CoreFit>): CoreFit => ({ style: null, fit: [], off: [], ...over });

describe("slotItems", () => {
  it("tira os desconhecidos e mantém a ordem sem build escolhida", () => {
    expect(ids(slotItems([it_(3084), it_(9999), it_(3152), it_(3742)], A))).toEqual([3084, 3152, 3742]);
  });
  it("põe os que combinam na frente e tira os de outra build", () => {
    const f = fit({ fit: [3742], off: [3152] });
    expect(ids(slotItems([it_(3084), it_(3152), it_(3742)], A, f))).toEqual([3742, 3084]);
  });
  it("se só sobram os de outra build, mostra todos", () => {
    const f = fit({ off: [3152, 4645] });
    expect(ids(slotItems([it_(3152), it_(4645)], A, f))).toEqual([3152, 4645]);
  });
  it("sem os dados do cliente, nada", () => {
    expect(slotItems([it_(3084)], null)).toEqual([]);
  });
});

describe("núcleos", () => {
  const fits = [fit({ style: "tank" }), fit({ style: "ap" }), fit({ style: "ap" }), fit({ style: "tank" })];
  const b = build({
    core: [combo([3084, 3742, 3047], 500), combo([9999], 900), combo([3152, 4645, 3020], 50), combo([4401, 9999], 400)],
    coreFit: fits,
  });

  it("coreSets: só os com amostra e itens conhecidos, cada um com o próprio estilo", () => {
    const sets = coreSets(b, A, 100);
    expect(sets.map((s) => s.ids)).toEqual([[3084, 3742, 3047], [4401]]);
    // O estilo é o do núcleo na lista original, não o da posição depois do filtro.
    expect(sets.map((s) => s.fit)).toEqual([fits[0], fits[3]]);
  });
  it("coreSets: sem núcleo, sem dados do cliente ou sem amostra, nada", () => {
    expect(coreSets(build({ core: undefined as unknown as Combo[] }), A, 1)).toEqual([]);
    expect(coreSets(b, null, 1)).toEqual([]);
    expect(coreSets(b, A, 10_000)).toEqual([]);
  });

  const set = (name: string, style: CoreFit["style"]): CoreSet => ({ combo: combo([Number(name.charCodeAt(0))], 100), ids: [], fit: fit({ style }) });

  it("chosenCore: o escolhido se ainda está na lista, senão o mais jogado", () => {
    const sets = coreSets(b, A, 100);
    expect(chosenCore(sets, ["4401", "9999"])).toBe(sets[1]);
    expect(chosenCore(sets, ["1", "2"])).toBe(sets[0]);
    expect(chosenCore(sets, null)).toBe(sets[0]);
    expect(chosenCore(sets, undefined)).toBe(sets[0]);
    expect(chosenCore([], ["4401"])).toBeUndefined();
  });
  it("coreOptions: o mais jogado de cada estilo primeiro, até 3, na ordem de partidas", () => {
    const [a, b2, c, d, e] = [set("A", "ap"), set("B", "ap"), set("C", "tank"), set("D", null), set("E", "ad")];
    expect(coreOptions([a, b2, c, d, e])).toEqual([a, c, e]);
  });
  it("coreOptions: completa com os outros quando faltam estilos", () => {
    const [a, b2, c, d] = [set("A", "ap"), set("B", "ap"), set("C", null), set("D", "ap")];
    expect(coreOptions([a, b2, c, d])).toEqual([a, b2, c]);
    expect(coreOptions([])).toEqual([]);
  });
});

describe("firstBack", () => {
  it("sem consumíveis, berloques, selva, o que já está nos dois primeiros inícios e o que tem pouca amostra; até 4", () => {
    const b = build({
      startSets: [combo([1102, 2003], 900), combo([1028, 2003], 500), combo([1011], 100)],
      earlyItems: [it_(1028), it_(3340), it_(2003), it_(1011), it_(3009, 50), it_(3084, 300), it_(9999), it_(3065, 200), it_(3068, 200), it_(3075, 150)],
    });
    expect(ids(firstBack(b, A, 100))).toEqual([1011, 3084, 3065, 3068]);
  });
  it("vazia sem itens de primeira volta", () => {
    expect(firstBack(build({ earlyItems: undefined as unknown as ItemStat[] }), A, 1)).toEqual([]);
  });
});

describe("situationalItems", () => {
  const b = build({
    wr: 50,
    slots: [[it_(3084, 500), it_(3742, 400)], [it_(3065, 300)]],
    boots: [it_(3047, 600), it_(3111, 300)],
    winningItems: [
      it_(3075, 150, 56), it_(3084, 500, 55), it_(3020, 300, 55), it_(3340, 900, 55), it_(6665, 50, 70),
      it_(2502, 200, 53), it_(4401, 200, 53), it_(3068, 200, 52), it_(1011, 200, 51.5),
    ],
  });

  it("WR: maior WR com amostra, fora das posições, botas, berloques e núcleo; até 4", () => {
    expect(ids(situationalItems(b, A, 100, "wr"))).toEqual([3075, 2502, 4401, 3068]);
  });
  it("WR: sem os do núcleo escolhido e sem os de outra build", () => {
    const core: CoreSet = { combo: combo([2502], 500), ids: [2502], fit: fit({ off: [4401] }) };
    expect(ids(situationalItems(b, A, 100, "wr", core))).toEqual([3075, 3068, 1011]);
  });
  it("WPA: ordena pelo ganho contra o WR do campeão, sem corte de amostra", () => {
    // O 6665 tem poucas partidas (fica de fora no WR), mas o WR alto dele ganha no WPA mesmo encolhido.
    expect(ids(situationalItems(b, A, 100, "wpa"))).toEqual([6665, 3075, 2502, 4401]);
  });
  it("WR: pelo WR encolhido pela amostra (75% em 30 partidas não passa na frente de 58% em milhares)", () => {
    const small = build({ wr: 52, winningItems: [it_(3075, 30, 75), it_(2502, 5000, 58), it_(4401, 5000, 57)] });
    expect(ids(situationalItems(small, A, 10, "wr"))).toEqual([2502, 4401, 3075]);
    const big = build({ wr: 52, winningItems: [it_(3075, 20_000, 75), it_(2502, 5000, 58)] });
    expect(ids(situationalItems(big, A, 10, "wr"))).toEqual([3075, 2502]);
  });
  it("WPA: só os que ganham", () => {
    const worse = build({ wr: 54, winningItems: [it_(3075, 1000, 56), it_(2502, 1000, 53), it_(3068, 1000, 50)] });
    expect(ids(situationalItems(worse, A, 100, "wpa"))).toEqual([3075]);
  });
});

describe("winRuneSet", () => {
  const rs = (key: number, wr: number, n: number): RuneSet => ({ primary: [key, 8126, 8140, 8106], secondary: [8224, 8234], shards: [5008, 5010, 5011], wr, n });
  const pick = rs(9923, 52, 10_000);
  it("amostra grande e WR encolhido maior: a de maior WR", () => {
    const win = rs(8112, 55, 3000);
    expect(winRuneSet(build({ wr: 51, runesPick: pick, runesWin: win }), 200)).toBe(win);
  });
  it("abaixo do corte ou sem passar a mais jogada depois de encolher: a mais jogada", () => {
    expect(winRuneSet(build({ wr: 51, runesPick: pick, runesWin: rs(8112, 70, 150) }), 200)).toBe(pick);
    expect(winRuneSet(build({ wr: 51, runesPick: pick, runesWin: rs(8112, 53, 250) }), 200)).toBe(pick);
    // o corte menor do confronto vale do mesmo jeito
    const win = rs(8112, 70, 150);
    expect(winRuneSet(build({ wr: 51, runesPick: pick, runesWin: win }), 100)).toBe(win);
  });
  it("só uma das duas: ela", () => {
    const win = rs(8112, 70, 5);
    expect(winRuneSet(build({ runesPick: null, runesWin: win }), 200)).toBe(win);
    expect(winRuneSet(build({ runesPick: pick, runesWin: null }), 200)).toBe(pick);
    expect(winRuneSet(build(), 200)).toBeNull();
  });
});

describe("bestSkillPath", () => {
  const top = combo([1, 2, 3], 8000, 52);
  it("ordena pelo WR encolhido: 60% em 12 partidas não vence 55% em 3000", () => {
    const tiny = combo([3, 2, 1], 12, 60);
    const solid = combo([2, 1, 3], 3000, 55);
    expect(bestSkillPath([top, tiny, solid], 52, 10)).toBe(solid);
  });
  it("nada quando o melhor é o mais jogado, fica abaixo do corte ou ganha por menos de 1 ponto", () => {
    expect(bestSkillPath([top, combo([3, 2, 1], 5, 70)], 52, 10)).toBeNull();
    expect(bestSkillPath([top, combo([3, 2, 1], 5000, 52.5)], 52, 10)).toBeNull();
    expect(bestSkillPath([combo([1, 2, 3], 8000, 56), combo([3, 2, 1], 3000, 55)], 52, 10)).toBeNull();
    expect(bestSkillPath([], 52, 10)).toBeNull();
  });
  it("WR alto com pouca amostra que não passa o mais jogado depois de encolher: nada", () => {
    // 58% em 40 partidas: cru é +6, encolhido (~52,7%) fica abaixo dos 53% em 8000
    expect(bestSkillPath([combo([1, 2, 3], 8000, 53), combo([3, 2, 1], 40, 58)], 52, 10)).toBeNull();
  });
});

describe("runas", () => {
  const page: OwnPage = {
    championId: 31, id: 1, name: "Minha", primaryStyle: 8100, subStyle: 8200,
    perks: [9923, 8126, 8140, 8106, 8224, 8237, 5008, 5010, 5011], active: true, savedAt: 0,
  };

  it("ownRuneSet separa principal (4), secundária (2) e fragmentos (3)", () => {
    expect(ownRuneSet(page)).toEqual({ primary: [9923, 8126, 8140, 8106], secondary: [8224, 8237], shards: [5008, 5010, 5011], wr: 0, n: 0 });
  });
  it("runeTrees acha a árvore da keystone e a outra com as duas secundárias", () => {
    const [p, s] = runeTrees(A.styles, ownRuneSet(page));
    expect(p?.id).toBe(8100);
    expect(s?.id).toBe(8200);
  });
  it("runeTrees não inventa secundária com runas de árvores diferentes", () => {
    const set: RuneSet = { ...ownRuneSet(page), secondary: [8224, 8446] };
    expect(runeTrees(A.styles, set)[1]).toBeUndefined();
    expect(runeTrees(undefined, set)).toEqual([undefined, undefined]);
  });
  it("runeTrees não usa a principal como secundária", () => {
    const set: RuneSet = { ...ownRuneSet(page), secondary: [8126, 8140] };
    expect(runeTrees(A.styles, set)[1]).toBeUndefined();
  });

  const stats: RuneStats = {
    primary: { "7": { pr: 1, wr: 51, n: 100 } },
    secondary: { "7": { pr: 2, wr: 52, n: 200 } },
    flex: { "7": { pr: 3, wr: 53, n: 300 } },
  };
  it("perkStat lê a tabela da posição (secundária 4–5, fragmento do meio 7, o resto na principal)", () => {
    expect([0, 1, 2, 3, 4, 5, 6, 7, 8].map((i) => perkStat(stats, 7, i)?.wr)).toEqual([51, 51, 51, 51, 52, 52, 51, 53, 51]);
    expect(perkStat(stats, 8, 0)).toBeUndefined();
    expect(perkStat(null, 7, 0)).toBeUndefined();
  });
  it("runeDiffs lista só as posições diferentes, com a diferença de WR quando as duas têm dado", () => {
    const mine: RuneSet = { primary: [1, 2, 3, 4], secondary: [5, 6], shards: [7, 8, 9], wr: 0, n: 0 };
    const other: RuneSet = { ...mine, primary: [1, 20, 3, 4], shards: [7, 80, 9] };
    const s: RuneStats = {
      primary: { "2": { pr: 1, wr: 54, n: 900 }, "20": { pr: 1, wr: 51.5, n: 5000 } },
      secondary: {},
      flex: { "8": { pr: 1, wr: 50, n: 40 } },
    };
    expect(runeDiffs(mine, other, s)).toEqual([
      { mine: 2, other: 20, delta: 2.5, n: 900 },
      { mine: 8, other: 80, delta: null, n: 40 },
    ]);
    expect(runeDiffs(mine, mine, s)).toEqual([]);
    expect(runeDiffs(mine, null, s)).toEqual([]);
    expect(runeDiffs(mine, other, null).map((d) => d.delta)).toEqual([null, null]);
  });
});

describe("ícones", () => {
  afterEach(() => void vi.unstubAllGlobals());
  it("sem caminho, nada", () => {
    expect(icon("")).toBe("");
    expect(icon(null)).toBe("");
    expect(icon(undefined)).toBe("");
  });
  it("no Windows o protocolo vira http://lcu.localhost; fora dele, lcu://", () => {
    vi.stubGlobal("navigator", { userAgent: "Mozilla/5.0 (Windows NT 10.0; Win64; x64)" });
    expect(icon("/a.png")).toBe("http://lcu.localhost/a.png");
    expect(championIcon(31)).toBe("http://lcu.localhost/lol-game-data/assets/v1/champion-icons/31.png");
    expect(championSplash(31)).toBe("http://lcu.localhost/splash/31");
    vi.stubGlobal("navigator", { userAgent: "Mozilla/5.0 (X11; Linux x86_64)" });
    expect(icon("/a.png")).toBe("lcu://localhost/a.png");
  });
});

describe("filtros", () => {
  it("elos, regiões e períodos têm nome traduzido", () => {
    expect(tiers().map(([v]) => v)).toEqual(["emerald_plus", "platinum_plus", "gold_plus", "diamond_plus", "d2_plus", "master_plus", "all"]);
    expect(tiers()[0][1]).toBe("Emerald+");
    expect(regions()[0]).toEqual(["all", "Global"]);
    expect(patches()).toEqual([["", "Current patch"], ["7", "Last 7 days"], ["30", "Last 30 days"]]);
    for (const [, name] of [...tiers(), ...regions(), ...patches()]) expect(name).not.toMatch(/^\w+\.\w+/);
  });
});
