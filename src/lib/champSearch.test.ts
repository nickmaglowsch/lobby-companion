// Busca de campeão pelo nome (`champSearch.ts`).
import { describe, expect, it } from "vitest";
import { findChampion, matches, plain, score, searchChampions, type Named } from "./champSearch";
import { mockAssets } from "./mock";

const extra: Named[] = [
  { name: "Miss Fortune", alias: "MissFortune" },
  { name: "Kai'Sa", alias: "Kaisa" },
  { name: "Nunu & Willump", alias: "Nunu" },
  { name: "Dr. Mundo", alias: "DrMundo" },
  { name: "Renata Glasc", alias: "Renata" },
];
/** Em ordem de nome, como a janela manda. */
const ALL = [...Object.values(mockAssets.champions), ...extra].sort((a, b) => a.name.localeCompare(b.name));
const names = (text: string, max = 10) => searchChampions(ALL, text, max).map((c) => c.name);

describe("plain", () => {
  it("tira acentos, pontuação, espaços e maiúsculas", () => {
    expect(plain("Kai'Sa")).toBe("kaisa");
    expect(plain("Nunu & Willump")).toBe("nunuwillump");
    expect(plain("Dr. Mundo")).toBe("drmundo");
    expect(plain("  Évelynn ")).toBe("evelynn");
    expect(plain("Jarvan IV")).toBe("jarvaniv");
  });
  it("mantém letras de outros alfabetos (busca e nome passam pela mesma conta)", () => {
    expect(plain("아리")).not.toBe("");
    expect(score({ name: "아리", alias: "Ahri" }, plain("아"))).toBe(1);
    expect(score({ name: "Ахри", alias: "Ahri" }, plain("ах"))).toBe(1);
  });
});

describe("score", () => {
  const c = (name: string, alias: string) => ({ name, alias });
  it("nome ou nome interno exato é o melhor", () => {
    expect(score(c("Vi", "Vi"), "vi")).toBe(0);
    expect(score(c("Wukong", "MonkeyKing"), "monkeyking")).toBe(0);
  });
  it("depois o começo do nome, de uma palavra (\"gath\" em Cho'Gath), do nome interno, as iniciais e o meio do nome", () => {
    expect(score(c("Viego", "Viego"), "vi")).toBe(1);
    expect(score(c("Miss Fortune", "MissFortune"), "fort")).toBe(2);
    expect(score(c("Wukong", "MonkeyKing"), "monkey")).toBe(3);
    expect(score(c("Miss Fortune", "MissFortune"), "mf")).toBe(4);
    expect(score(c("Jarvan IV", "JarvanIV"), "j4")).toBe(4);
    expect(score(c("Cho'Gath", "Chogath"), "gath")).toBe(2);
    expect(score(c("Cho'Gath", "Chogath"), "ath")).toBe(5);
  });
  it("não combina com busca vazia nem com letras que não estão no nome", () => {
    expect(score(c("Lux", "Lux"), "")).toBeNull();
    expect(score(c("Lux", "Lux"), "zz")).toBeNull();
  });
  it("iniciais exigem duas letras e um nome de mais de uma palavra", () => {
    expect(score(c("Lux", "Lux"), "l")).toBe(1);
    expect(score(c("Lee Sin", "LeeSin"), "ls")).toBe(4);
    expect(score(c("Talon", "Talon"), "tl")).toBeNull();
  });
});

describe("searchChampions", () => {
  it("acha com acento, apóstrofo e pelo nome interno", () => {
    expect(names("kaisa")).toEqual(["Kai'Sa"]);
    expect(names("KAI'SA")).toEqual(["Kai'Sa"]);
    expect(names("monkeyking")).toEqual(["Wukong"]);
    expect(names("khazix")).toEqual(["Kha'Zix"]);
    expect(names("nunu")).toEqual(["Nunu & Willump"]);
  });
  it("põe o exato antes do começo de nome (\"vi\" é a Vi, não o Viego)", () => {
    expect(names("vi")).toEqual(["Vi", "Viego"]);
  });
  it("acha pelas iniciais", () => {
    expect(names("mf")).toEqual(["Miss Fortune"]);
    expect(names("j4")).toEqual(["Jarvan IV"]);
  });
  it("no empate, fica a ordem da lista", () => {
    expect(names("l", 3)).toEqual(["Lee Sin", "Lillia", "Lux"]);
    // Depois do começo do nome, os que só têm a letra no meio.
    expect(names("l").slice(3)).toEqual(["Elise", "Nunu & Willump", "Renata Glasc", "Smolder", "Talon"]);
  });
  it("respeita o máximo", () => {
    expect(names("a", 2)).toHaveLength(2);
    expect(names("a", 0)).toEqual([]);
  });
  it("busca vazia ou só pontuação não acha nada", () => {
    expect(names("")).toEqual([]);
    expect(names("  '. ")).toEqual([]);
  });
});

describe("iniciais do nome interno e apelidos", () => {
  const c = (name: string, alias: string) => ({ name, alias });
  const MORE = [...ALL, c("Aurelion Sol", "AurelionSol"), c("LeBlanc", "Leblanc"), c("Tahm Kench", "TahmKench")]
    .sort((a, b) => a.name.localeCompare(b.name));
  const names = (text: string) => searchChampions(MORE, text, 10).map((x) => x.name);
  it("as iniciais vêm também das maiúsculas do nome interno, em qualquer idioma", () => {
    expect(score(c("厄运小姐", "MissFortune"), "mf")).toBe(4);
    expect(score(c("Мисс Фортуна", "MissFortune"), "mf")).toBe(4);
    expect(score(c("嘉文四世", "JarvanIV"), "j4")).toBe(4);
    expect(score(c("塔姆", "TahmKench"), "tk")).toBe(4);
    expect(names("tk")).toEqual(["Tahm Kench"]);
  });
  it("apelidos conhecidos valem como iniciais", () => {
    expect(names("ww")).toEqual(["Warwick"]);
    expect(names("lb")).toEqual(["LeBlanc"]);
    expect(names("asol")).toEqual(["Aurelion Sol"]);
    expect(score(c("狼人", "Warwick"), "ww")).toBe(4);
    expect(score(c("Lux", "Lux"), "ww")).toBeNull();
  });
  it("o nome exato ainda ganha de iniciais e apelidos", () => {
    const list = [c("Vi", "Vi"), c("Viktor", "Viktor"), c("Velkoz Imaginário", "VelkozImaginario")];
    expect(searchChampions(list, "vi", 3).map((x) => x.name)).toEqual(["Vi", "Viktor", "Velkoz Imaginário"]);
  });
});

describe("findChampion (Enter na busca do confronto e do clássico)", () => {
  it("acha sem acento e pelas iniciais, o melhor primeiro", () => {
    expect(findChampion(ALL, "kaisa")?.name).toBe("Kai'Sa");
    expect(findChampion(ALL, "mf")?.name).toBe("Miss Fortune");
    expect(findChampion(ALL, "vi")?.name).toBe("Vi");
    expect(findChampion(ALL, "  ")).toBeUndefined();
    expect(findChampion(ALL, "zzz")).toBeUndefined();
  });
});

describe("matches (filtro da tier list)", () => {
  it("texto vazio deixa todos; senão, a mesma busca", () => {
    const mf = { name: "Miss Fortune", alias: "MissFortune" };
    expect(matches(mf, "")).toBe(true);
    expect(matches(mf, "mf")).toBe(true);
    expect(matches(mf, "fort")).toBe(true);
    expect(matches(mf, "lux")).toBe(false);
  });
});
