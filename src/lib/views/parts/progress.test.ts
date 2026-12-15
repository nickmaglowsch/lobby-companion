// Nomes e formatos do progresso (`progress.ts`): medidas, diferenças, melhora e próximo degrau.
import { describe, expect, it } from "vitest";
import type { Achievement } from "$lib/types";
import { mockProgress } from "$lib/mockProgress";
import { setLocale } from "$lib/i18n/index.svelte";
import { useAchievements } from "./achievements.svelte";
import { achName, achText, better, change, goalText, medalName, metricName, nextStep, PILLARS, pillarName, value } from "./progress";

// As conquistas de verdade moram em `lobby-companion-achievements`; aqui, um catálogo de exemplo.
useAchievements([
  { id: "csLead", format: "int", text: { en: { name: "Lane owner", desc: "{n} CS ahead of your opponent at 10" }, pt_BR: { name: "Dono da rota", desc: "{n} de CS à frente do oponente aos 10" } } },
  { id: "firstBlood", format: "int", text: { en: { name: "First blood", desc: "{n} first bloods", desc_one: "{n} first blood" } } },
  { id: "earlyKp", format: "pct", text: { en: { name: "Everywhere", desc: "{n} kill participation until 14" } } },
]);

describe("value", () => {
  it("formata cada medida do jeito dela", () => {
    expect(value("csMin", 6.24)).toBe("6.2");
    expect(value("cs10", 61.6)).toBe("62");
    expect(value("visionMin", 0.914)).toBe("0.91");
    expect(value("kp", 0.583)).toBe("58.3%");
    expect(value("csDiff10", 4.4)).toBe("+4");
    expect(value("goldDiff15", -260.4)).toBe("−260");
  });
  it("nunca mostra \"+0\" nem \"−0\" nas diferenças", () => {
    expect(value("csDiff10", 0)).toBe("0");
    expect(value("csDiff10", -0.4)).toBe("0");
    expect(value("csDiff10", 0.4)).toBe("0");
  });
  it("medida desconhecida tem uma casa", () => {
    expect(value("nova", 2.345)).toBe("2.3");
  });
});

describe("change", () => {
  it("mostra a diferença sem sinal (a seta diz a direção)", () => {
    expect(change("csMin", -0.7)).toBe("0.7");
    expect(change("csDiff10", -260.4)).toBe("260");
    expect(change("cs10", 3.6)).toBe("4");
    expect(change("visionMin", -0.5)).toBe("0.50");
  });
  it("porcentagens viram pontos percentuais", () => {
    expect(change("kp", -0.07)).toBe("7.0 pp");
  });
});

describe("better", () => {
  it("ignora menos de meio passo da meta", () => {
    expect(better(6.0, 6.1, false, 0.3)).toBeNull();
    expect(better(0, 0, false, 1)).toBeNull();
  });
  it("diz se melhorou, conforme o lado bom", () => {
    expect(better(6.5, 6.0, false, 0.3)).toBe(true);
    expect(better(5.5, 6.0, false, 0.3)).toBe(false);
    expect(better(3, 5, true, 1)).toBe(true);
    expect(better(5, 3, true, 1)).toBe(false);
  });
  it("funciona com valores negativos (diferença de ouro)", () => {
    expect(better(-100, -400, false, 200)).toBe(true);
    expect(better(-400, -100, false, 200)).toBe(false);
  });
  it("medidas perto de zero não viram ruído", () => {
    // Diferença de CS aos 10 de +2 para +1: menos de meio passo (4), igual (era −50% em fração).
    expect(better(1, 2, false, 4)).toBeNull();
    expect(better(-1, 2, false, 4)).toBe(false);
    // Pego sozinho de 0 para 1: um passo inteiro, piorou.
    expect(better(1, 0, true, 1)).toBe(false);
    // CS/min de 7,0 para 6,3: mais de dois passos, piorou.
    expect(better(6.3, 7.0, false, 0.3)).toBe(false);
  });
});

describe("nextStep", () => {
  const ach = (medal: 0 | 1 | 2 | 3, val: number): Achievement => ({
    id: "csLead", pillar: "lane", medal, steps: [5, 10, 20], value: val, live: true, unlocked: null, game: null,
  });
  it("é nulo com a conquista completa", () => {
    expect(nextStep(ach(3, 50))).toBeNull();
  });
  it("mostra o próximo degrau e quanto do caminho já foi", () => {
    expect(nextStep(ach(0, 2))).toEqual({ medal: 1, at: 5, part: 0.4 });
    expect(nextStep(ach(1, 7))).toEqual({ medal: 2, at: 10, part: 0.4 });
    expect(nextStep(ach(2, 15))).toEqual({ medal: 3, at: 20, part: 0.5 });
  });
  it("prende o caminho entre 0 e 1", () => {
    expect(nextStep(ach(1, 2))?.part).toBe(0);
    expect(nextStep(ach(0, 9))?.part).toBe(1);
  });
});

describe("textos", () => {
  it("metas com o sinal do lado bom", () => {
    expect(goalText("cs10", 62, false)).toBe("CS at 10 ≥ 62");
    expect(goalText("deathsLate", 1.5, true)).toBe("Deaths after 25 ≤ 1.5");
    expect(goalText("kp", 0.55, false)).toBe("Kill participation ≥ 55.0%");
  });
  it("conquistas com o número no formato do catálogo", () => {
    expect(achName("csLead")).toBe("Lane owner");
    expect(achText("csLead", 15)).toBe("15 CS ahead of your opponent at 10");
    expect(achText("earlyKp", 0.82)).toBe("82.0% kill participation until 14");
  });
  it("conquista com 1 vai no singular", () => {
    expect(achText("firstBlood", 1)).toBe("1 first blood");
    expect(achText("firstBlood", 5)).toBe("5 first bloods");
  });
  it("no idioma da janela, senão em inglês; fora do catálogo, o id", async () => {
    await setLocale("pt_BR");
    expect(achName("csLead")).toBe("Dono da rota");
    expect(achName("firstBlood")).toBe("First blood");
    await setLocale("en_US");
    expect(achName("gone")).toBe("gone");
    expect(achText("gone", 3)).toBe("3.0");
  });
  it("medalha 0 não tem nome", () => {
    expect(medalName(0)).toBe("");
    expect(medalName(1)).toBe("Bronze");
    expect(medalName(3)).toBe("Gold");
  });
  it("todo pilar e toda medida do exemplo têm nome traduzido", () => {
    for (const p of PILLARS) expect(pillarName(p)).not.toMatch(/^pillar\./);
    for (const p of mockProgress.pillars) expect(metricName(p.metric)).not.toMatch(/^progress\.metric\./);
  });
  it("tem os 10 pilares, sem repetir", () => {
    expect(PILLARS).toHaveLength(10);
    expect(new Set(PILLARS).size).toBe(10);
  });
});
