// Partes puras do estado da janela (`app.svelte.ts`): o que é derivado do snapshot, dos dados do cliente
// e das configurações. Nada aqui chama o backend: só atribui o estado e lê o resultado.
import { beforeEach, describe, expect, it } from "vitest";
import type { Build, OwnPage, Snapshot } from "./types";
import { app, layouts } from "./app.svelte";
import { mockAssets, mockSettings, mockSnapshot } from "./mock";

const snap = (over: Partial<Snapshot> = {}): Snapshot => ({ ...structuredClone(mockSnapshot), ...over });
const page = (over: Partial<OwnPage>): OwnPage => ({
  championId: 31, id: 1, name: "Minha", primaryStyle: 8100, subStyle: 8200,
  perks: [9923, 8126, 8140, 8106, 8224, 8237, 5008, 5010, 5011], active: false, savedAt: 0, ...over,
});

beforeEach(() => {
  app.assets = mockAssets;
  app.settings = structuredClone(mockSettings);
  app.snap = snap();
  app.ownPages = [];
});

describe("layouts", () => {
  it("os quatro layouts com o nome traduzido", () => {
    expect(layouts().map(([l]) => l)).toEqual(["phase", "grid", "tabs", "classic"]);
    for (const [, name] of layouts()) expect(name).not.toMatch(/^layout\./);
  });
});

describe("stage", () => {
  it("segue a etapa da seleção: bans → escolha → build", () => {
    app.snap = snap({ inChampSelect: true, banning: true, locked: false });
    expect(app.stage).toBe("bans");
    app.snap = snap({ inChampSelect: true, banning: false, locked: false });
    expect(app.stage).toBe("picks");
    app.snap = snap({ inChampSelect: true, banning: false, locked: true });
    expect(app.stage).toBe("build");
  });
  it("fora da seleção, o build em tela ou nada", () => {
    app.snap = snap({ inChampSelect: false });
    expect(app.stage).toBe("build");
    app.snap = snap({ inChampSelect: false, build: null });
    expect(app.stage).toBe("idle");
    app.snap = null;
    expect(app.stage).toBe("idle");
  });
});

describe("campeões", () => {
  it("lista em ordem de nome", () => {
    const names = app.champions.map((c) => c.name);
    expect(names).toEqual([...names].sort((a, b) => a.localeCompare(b, "en-US")));
    expect(names).toHaveLength(Object.keys(mockAssets.champions).length);
  });
  it("findChampion: nome exato antes do começo do nome, sem diferença de maiúsculas e espaços", () => {
    expect(app.findChampion("vi")?.name).toBe("Vi");
    expect(app.findChampion("  LUX ")?.name).toBe("Lux");
    expect(app.findChampion("lee")?.name).toBe("Lee Sin");
    expect(app.findChampion("")).toBeUndefined();
    expect(app.findChampion("zzz")).toBeUndefined();
  });
  it("champName: o nome, ou o id quando o cliente não conhece", () => {
    expect(app.champName(99)).toBe("Lux");
    expect(app.champName(99999)).toBe("#99999");
  });
  it("sem os dados do cliente, nenhum campeão", () => {
    app.assets = null;
    expect(app.champions).toEqual([]);
    expect(app.champName(99)).toBe("#99");
  });
});

describe("build em tela", () => {
  it("minGames: a configuração, ou o corte do confronto", () => {
    const b = app.build!;
    app.settings!.minGames = 200;
    app.snap = snap({ build: { ...b, vs: null } });
    expect(app.minGames).toBe(200);
    app.snap = snap({ build: { ...b, vs: { championId: 14, lane: "jungle", usualWr: 50 }, n: 1000 } });
    expect(app.minGames).toBe(50);
  });
  it("lanes: só as com ao menos 1% das partidas", () => {
    const b: Build = { ...app.build!, lanes: [["jungle", 90], ["top", 5], ["middle", 0.9], ["support", 1]] };
    app.snap = snap({ build: b });
    expect(app.lanes.map(([l]) => l)).toEqual(["jungle", "top", "support"]);
  });
  it("place: a lane, ou o modo no ARAM", () => {
    const b = app.build!;
    expect(app.place({ ...b, lane: "jungle", aram: false })).toBe("Jungle");
    expect(app.place({ ...b, lane: "", aram: true })).toBe("ARAM");
  });
  it("aram: ARAM e Desordem não têm lanes nem bans", () => {
    app.snap = snap({ mode: "rift" });
    expect(app.aram).toBe(false);
    app.snap = snap({ mode: "aram" });
    expect(app.aram).toBe(true);
    app.snap = snap({ mode: "mayhem" });
    expect(app.aram).toBe(true);
  });
});

describe("runas", () => {
  it("a página própria escolhida do campeão em tela vence", () => {
    app.ownPages = [page({ id: 1 }), page({ id: 2, active: true }), page({ id: 3, championId: 99, active: true })];
    expect(app.championPages.map((p) => p.id)).toEqual([1, 2]);
    expect(app.ownPage?.id).toBe(2);
    expect(app.runeTab).toBe("own:2");
    expect(app.runeSet?.primary).toEqual([9923, 8126, 8140, 8106]);
  });
  it("sem página própria, segue a escolha das configurações", () => {
    const b = app.build!;
    app.settings!.runeChoice = "win";
    expect(app.runeTab).toBe("win");
    expect(app.runeSet).toBe(b.runesWin ?? b.runesPick);
    app.settings!.runeChoice = "pick";
    expect(app.runeSet).toBe(b.runesPick);
  });
  it("maior WR sem dado cai na mais jogada", () => {
    app.settings!.runeChoice = "win";
    app.snap = snap({ build: { ...app.build!, runesWin: null } });
    expect(app.runeSet).toBe(app.build!.runesPick);
  });
  it("sem build, sem runas", () => {
    app.snap = snap({ build: null });
    expect(app.runeSet).toBeNull();
  });
});

describe("núcleo", () => {
  it("o escolhido no snapshot, senão o mais jogado", () => {
    expect(app.cores.map((c) => c.combo.ids)).toEqual([["3084", "3009", "3742"], ["3068", "3047", "2502"], ["3152", "3020", "4645"]]);
    expect(app.core?.combo.ids).toEqual(app.cores[0].combo.ids);
    app.snap!.coreChoice = ["3152", "3020", "4645"];
    expect(app.core?.combo.ids).toEqual(["3152", "3020", "4645"]);
    // Núcleo que saiu da lista volta ao mais jogado.
    app.snap!.coreChoice = ["1", "2", "3"];
    expect(app.core?.combo.ids).toEqual(app.cores[0].combo.ids);
  });
  it("cada opção leva o nome do estilo; estilo repetido ganha número", () => {
    expect(app.coreOptions.map((c) => app.coreName(c))).toEqual(["Tank 1", "Tank 2", "AP"]);
  });
  it("núcleo abaixo da amostra mínima sai das opções", () => {
    app.settings!.minGames = 1000;
    expect(app.cores.map((c) => c.combo.n)).toEqual([1370]);
    expect(app.coreOptions.map((c) => app.coreName(c))).toEqual(["Tank"]);
  });
});
