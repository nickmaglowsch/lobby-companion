// Causa de cada morte e foco da partida (`focus.ts`), com os textos reais do `en.json`.
import { describe, expect, it } from "vitest";
import type { DeathTag, Review } from "$lib/types";
import en from "$lib/i18n/locales/en.json";
import { mockHome, mockReview } from "$lib/mockProfile";
import { DEATH_TAGS, RULES, TIP_RULES, deathTags, focusView, isTag, knownRule, lostPhaseText, nextRule, phaseName, ruleOfGame, ruleRecord, ruleText, tagHint, tagLabel } from "./focus";

const keys = en as Record<string, string>;
/** A análise de exemplo do Rift com outro foco e outras mortes. */
const review = (o: Partial<Review> = {}): Review => ({ ...mockReview(2), ...o });

describe("etiquetas de uma morte", () => {
  it("na ordem do enum, sem repetir e só as conhecidas", () => {
    expect(deathTags({ tags: ["greedy", "behind", "greedy"] })).toEqual(["behind", "greedy"]);
    expect(deathTags({ tags: ["revenge", "algoNovo" as DeathTag] })).toEqual(["revenge"]);
    expect(deathTags({ tags: [] })).toEqual([]);
  });
  it("resposta antiga, sem o campo, não quebra", () => {
    expect(deathTags({} as { tags: DeathTag[] })).toEqual([]);
  });
  it("ouro parado mostra o ouro quando se sabe", () => {
    expect(tagLabel("greedy", 1450)).toBe("1,450 gold in pocket");
    expect(tagLabel("greedy", 1312.6)).toBe("1,313 gold in pocket");
    expect(tagLabel("greedy", null)).toBe(keys["review.tag.greedy"]);
    expect(tagLabel("behind", 1450)).toBe(keys["review.tag.behind"]);
  });
  it("isTag separa as etiquetas dos pontos", () => {
    expect(isTag("revenge")).toBe(true);
    expect(isTag("earlyDeaths")).toBe(false);
  });
});

describe("textos", () => {
  it("toda etiqueta tem nome e explicação; toda regra tem texto", () => {
    for (const x of DEATH_TAGS) {
      expect(keys[`review.tag.${x}`], x).toBeTruthy();
      expect(tagHint(x)).toBe(keys[`review.tagHint.${x}`]);
    }
    for (const x of RULES) expect(ruleText(x), x).toBe(keys[`review.rule.${x}`]);
  });
  it("as regras dos hábitos do \"Seu plano\" são as mesmas da análise", () => {
    for (const x of ["earlyDeaths", "caught", "laneGold", "laneCs"]) expect(keys[`review.rule.${x}`]).toBe(keys[`ownPlan.rule.${x}`]);
  });
  it("os ids de ponto não repetem as etiquetas", () => {
    expect(TIP_RULES.filter((x) => isTag(x))).toEqual([]);
  });
});

describe("foco", () => {
  it("sem foco, nada", () => {
    expect(focusView(review({ focus: null }))).toBeNull();
  });
  it("regra que a janela não conhece (backend mais novo): nada", () => {
    expect(focusView(review({ focus: { tip: "objectiveDeaths", rule: "algoNovo", times: [] } }))).toBeNull();
  });
  it("regra de uma causa: em quantas das mortes do ponto ela aparece, o título dele e o ponto (com o custo)", () => {
    const r = review();
    const f = focusView(r)!;
    expect(f.rule).toBe("beforeObjective");
    expect(f.why).toEqual(["Before objective in 2 of 2 deaths", "Enemy took an epic monster within 60 s of your death: 2× (20:38, 23:41)"]);
    expect(f.tip).toBe(r.tips[0]);
    expect(f.tip).toMatchObject({ gold: -3530, chance: -0.162 });
  });
  it("métrica de mortes (sem momentos): conta entre todas", () => {
    const f = focusView(review({ focus: { tip: "deaths", rule: "beforeObjective", times: [] } }))!;
    expect(f.why[0]).toBe("Before objective in 2 of 5 deaths");
  });
  it("regra do próprio ponto: só o título, sem a linha da causa", () => {
    const f = focusView(review({ focus: { tip: "cs", rule: "cs", times: [] } }))!;
    expect(f.rule).toBe("cs");
    expect(f.why).toHaveLength(1);
    expect(f.why[0]).toContain("CS/min");
  });
  it("causa que não aparece nas mortes do ponto: sem a linha da causa", () => {
    const f = focusView(review({ focus: { tip: "costlyDeath", rule: "revenge", times: [702000] } }))!;
    expect(f.why).toEqual([expect.stringContaining("11:42")]);
  });
  it("ponto que não veio na lista: só a regra", () => {
    expect(focusView(review({ focus: { tip: "thrown", rule: "thrown", times: [] } }))).toEqual({ rule: "thrown", why: [], tip: null });
  });
});

describe("regra desta partida", () => {
  it("a regra, se cumpriu e o placar dela", () => {
    expect(ruleOfGame(review())).toEqual({ rule: "earlyDeaths", kept: true, games: 5, keptGames: 3 });
    expect(ruleRecord("review.ruleRecord", 5, 3)).toBe("Kept in 3 of 5 games with this rule");
  });
  it("sem regra, regra desconhecida ou fora do Rift: nada", () => {
    expect(ruleOfGame(review({ rule: null }))).toBeNull();
    expect(ruleOfGame(review({ rule: { rule: "algoNovo", kept: true, games: 1, keptGames: 1 } }))).toBeNull();
    expect(ruleOfGame(review({ rift: false }))).toBeNull();
  });
  it("etiqueta também é regra", () => {
    expect(ruleOfGame(review({ rule: { rule: "greedy", kept: false, games: 2, keptGames: 0 } }))?.rule).toBe("greedy");
  });
  it("sem partidas contadas ou com número que não fecha, sem o placar", () => {
    expect(ruleRecord("review.ruleRecord", 0, 0)).toBeNull();
    expect(ruleRecord("review.ruleRecord", 2, 3)).toBeNull();
    expect(ruleRecord("ownPlan.ruleRecord", 8, 5)).toBe("Kept in 5 of the last 8 games with it");
  });
});

describe("onde a partida foi perdida", () => {
  it("a fase pelo nome da economia e a queda do ouro sem sinal", () => {
    expect(lostPhaseText(review())).toBe("Mid game: your team's gold fell by 6,800");
    expect(lostPhaseText(review({ lostPhase: { phase: "early", gold: -1234.6 } }))).toBe("Laning phase: your team's gold fell by 1,235");
  });
  it("sem queda de ouro (perdeu à frente): a chance de vitória", () => {
    expect(lostPhaseText(review({ lostPhase: { phase: "late", gold: 0 } }))).toBe("Late game: your win chance fell the most");
    expect(lostPhaseText(review({ lostPhase: { phase: "late", gold: 900 } }))).toBe("Late game: your win chance fell the most");
  });
  it("vitória, fora do Rift ou sem o dado: nada", () => {
    expect(lostPhaseText(review({ win: true }))).toBeNull();
    expect(lostPhaseText(review({ rift: false }))).toBeNull();
    expect(lostPhaseText(review({ lostPhase: null }))).toBeNull();
  });
  it("as três fases têm nome", () => {
    expect([phaseName("early"), phaseName("mid"), phaseName("late")]).toEqual([keys["perf.phase.lane"], keys["perf.phase.mid"], keys["perf.phase.late"]]);
  });
});

describe("regra para a próxima partida e a desta partida", () => {
  it("a da inicial: só regra conhecida, com o \"cumprida em\"", () => {
    expect(nextRule(mockHome.rule)).toEqual({ rule: "beforeObjective", games: 4, kept: 2 });
    expect(ruleRecord("ownPlan.ruleRecord", 4, 2)).toBe("Kept in 2 of the last 4 games with it");
    expect(nextRule({ rule: "algoNovo", games: 3, kept: 1 })).toBeNull();
    expect(nextRule(null)).toBeNull();
    expect(nextRule(undefined)).toBeNull();
  });
  it("a da partida (tela de carregamento e aviso do overlay): só regra conhecida", () => {
    expect(knownRule("caught")).toBe("caught");
    expect(knownRule("greedy")).toBe("greedy");
    expect(knownRule("algoNovo")).toBeNull();
    expect(knownRule("")).toBeNull();
    expect(knownRule(null)).toBeNull();
  });
});
