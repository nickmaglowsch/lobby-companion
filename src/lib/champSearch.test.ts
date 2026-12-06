// Busca de campeão pelo nome (`champSearch.ts`).
import { describe, expect, it } from "vitest";
import { plain, score, searchChampions, type Named } from "./champSearch";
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
