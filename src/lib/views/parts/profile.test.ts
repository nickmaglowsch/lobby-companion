// Textos e contas das telas inicial e de fim de partida (`profile.ts`), com os textos reais do `en.json`.
import { afterEach, describe, expect, it, vi } from "vitest";
import type { Averages, MatchLine, Review, ReviewDeath, ReviewMetric, ReviewRow, ReviewTip } from "$lib/types";
import { i18n, setLocale } from "$lib/i18n/index.svelte";
import { mockHome, mockReview } from "$lib/mockProfile";
import {
  against, ago, at, championPool, clock, compact, chanceText, dayName, expected, fullDate, date, goldText, habitFor, habitName, habitText, kda, lossParts, objectiveList, placing,
  pointsName, pointsShort, pointsTier, queueName, rankName, rankPoints, session, statValue, textWidth, tierName, tipText, zoneName,
} from "./profile";

const rank = (tier: string, division: number, lp = 0) => ({ tier, division, lp });

describe("rankPoints", () => {
  it("vale 100 por divisão e 400 por elo, como o `profile::points` do Rust", () => {
    expect(rankPoints(rank("IRON", 4))).toBe(0);
    expect(rankPoints(rank("GOLD", 4))).toBe(1200);
    expect(rankPoints(rank("GOLD", 1, 99))).toBe(1599);
    expect(rankPoints(rank("GOLD", 2, 50))).toBe(1450);
    expect(rankPoints(rank("PLATINUM", 4))).toBe(1600);
    expect(rankPoints(rank("DIAMOND", 1, 100))).toBe(2800);
  });
  it("aceita o elo em minúsculas", () => {
    expect(rankPoints(rank("gold", 2, 50))).toBe(1450);
  });
  it("põe a divisão V (até 2018) 100 abaixo da IV, menos no Ferro, que nunca a teve", () => {
    expect(rankPoints(rank("BRONZE", 5))).toBe(300);
    expect(rankPoints(rank("SILVER", 5))).toBe(rankPoints(rank("SILVER", 4)) - 100);
    expect(rankPoints(rank("IRON", 5))).toBe(rankPoints(rank("IRON", 4)));
  });
  it("do Mestre para cima só conta o PdL, sem divisões", () => {
    expect(rankPoints(rank("MASTER", 0, 0))).toBe(2800);
    expect(rankPoints(rank("GRANDMASTER", 0, 350))).toBe(3150);
    expect(rankPoints(rank("CHALLENGER", 1, 1200))).toBe(4000);
  });
  it("limita a divisão a 1 por cima", () => {
    expect(rankPoints(rank("GOLD", 0, 10))).toBe(rankPoints(rank("GOLD", 1, 10)));
  });
});

describe("pointsTier, pointsName e pointsShort", () => {
  it("acham o elo pelos pontos", () => {
    expect(pointsTier(0)).toBe("IRON");
    expect(pointsTier(399)).toBe("IRON");
    expect(pointsTier(400)).toBe("BRONZE");
    expect(pointsTier(2799)).toBe("DIAMOND");
    expect(pointsTier(2800)).toBe("MASTER");
    expect(pointsTier(9000)).toBe("MASTER");
    expect(pointsTier(-50)).toBe("IRON");
  });
  it("dão o nome com a divisão, sem divisão do Mestre para cima", () => {
    expect(pointsName(0)).toBe("Iron IV");
    expect(pointsName(399)).toBe("Iron I");
    expect(pointsName(400)).toBe("Bronze IV");
    expect(pointsName(1450)).toBe("Gold II");
    expect(pointsName(2799)).toBe("Diamond I");
    expect(pointsName(2800)).toBe("Master");
    expect(pointsName(3500)).toBe("Master");
  });
  it("ida e volta: o nome dos pontos de um elo é o próprio elo", () => {
    for (const tier of ["IRON", "BRONZE", "SILVER", "GOLD", "PLATINUM", "EMERALD", "DIAMOND"]) {
      for (const division of [4, 3, 2, 1]) {
        const p = rankPoints(rank(tier, division, 42));
        expect(pointsName(p)).toBe(rankName({ tier, division }));
      }
    }
  });
  it("dão o nome curto do eixo: inicial em inglês e a divisão; acima do Mestre, o PdL", () => {
    expect(pointsShort(0)).toBe("I4");
    expect(pointsShort(1450)).toBe("G2");
    expect(pointsShort(1600)).toBe("P4");
    expect(pointsShort(1999)).toBe("P1");
    expect(pointsShort(2000)).toBe("E4");
    expect(pointsShort(2800)).toBe("M");
    expect(pointsShort(3100)).toBe("M300");
    expect(pointsShort(-50)).toBe("I4");
  });
  it("não traduzem a inicial (em português, Prata e Platina começariam com P)", async () => {
    await setLocale("pt_BR");
    try {
      expect(pointsShort(800)).toBe("S4");
      expect(pointsShort(1600)).toBe("P4");
      expect(pointsName(800)).toBe("Prata IV");
    } finally {
      await setLocale("en_US");
    }
  });
});

describe("tierName e rankName", () => {
  it("traduzem o elo do cliente e o filtro do lolalytics", () => {
    expect(tierName("GOLD")).toBe("Gold");
    expect(tierName("gold")).toBe("Gold");
    expect(tierName("master_plus")).toBe("Master+");
    expect(tierName("emerald_plus")).toBe("Emerald+");
  });
  it("põem a divisão em algarismos romanos, sem divisão quando é 0", () => {
    expect(rankName({ tier: "GOLD", division: 3 })).toBe("Gold III");
    expect(rankName({ tier: "IRON", division: 4 })).toBe("Iron IV");
    expect(rankName({ tier: "MASTER", division: 0 })).toBe("Master");
    expect(rankName({ tier: "CHALLENGER", division: 0 })).toBe("Challenger");
  });
});

describe("queueName", () => {
  it("nomeia as filas conhecidas", () => {
    expect(queueName(420)).toBe("Solo");
    expect(queueName(440)).toBe("Flex");
    for (const q of [400, 430, 480, 490]) expect(queueName(q)).toBe("Normal");
    expect(queueName(450)).toBe("ARAM");
    for (const q of [2400, 2401, 2403, 2405, 2410]) expect(queueName(q)).toBe("ARAM: Mayhem");
  });
  it("cai em \"outro modo\" no resto", () => {
    expect(queueName(1700)).toBe("Other mode");
    expect(queueName(0)).toBe("Other mode");
  });
});

describe("clock e at", () => {
  it("formatam segundos como m:ss, sem horas", () => {
    expect(clock(0)).toBe("0:00");
    expect(clock(9)).toBe("0:09");
    expect(clock(59.9)).toBe("0:59");
    expect(clock(60)).toBe("1:00");
    expect(clock(1646)).toBe("27:26");
    expect(clock(3600)).toBe("60:00");
  });
  it("at recebe milissegundos e corta a fração", () => {
    expect(at(0)).toBe("0:00");
    expect(at(1646000)).toBe("27:26");
    expect(at(1646999)).toBe("27:26");
    expect(at(702000)).toBe("11:42");
  });
});

describe("ago e dayName", () => {
  const NOW = new Date(2026, 2, 10, 15, 0, 0).getTime();
  const MIN = 60_000;
  const HOUR = 60 * MIN;
  const DAY = 24 * HOUR;
  const rel = (n: number, unit: Intl.RelativeTimeFormatUnit) =>
    new Intl.RelativeTimeFormat("en-US", { numeric: "auto", style: "short" }).format(n, unit);
  const relDay = (n: number) => new Intl.RelativeTimeFormat("en-US", { numeric: "auto" }).format(n, "day");

  afterEach(() => void vi.useRealTimers());
  const freeze = () => {
    vi.useFakeTimers();
    vi.setSystemTime(NOW);
  };

  it("usa minutos até 1 h, horas até 1 dia e dias depois", () => {
    freeze();
    expect(ago(NOW)).toBe(rel(0, "minute"));
    expect(ago(NOW - 5 * MIN)).toBe(rel(-5, "minute"));
    expect(ago(NOW - 59 * MIN)).toBe(rel(-59, "minute"));
    expect(ago(NOW - 60 * MIN)).toBe(rel(-1, "hour"));
    expect(ago(NOW - 23 * HOUR)).toBe(rel(-23, "hour"));
    expect(ago(NOW - 24 * HOUR)).toBe(rel(-1, "day"));
    expect(ago(NOW - 3 * DAY)).toBe(rel(-3, "day"));
  });
  it("nunca fala de futuro (relógio adiantado vira \"agora\")", () => {
    freeze();
    expect(ago(NOW + 10 * MIN)).toBe(rel(0, "minute"));
  });
  it("dayName conta dias do calendário e, depois de uma semana, mostra a data", () => {
    freeze();
    expect(dayName(NOW - 14 * HOUR)).toBe(relDay(0)); // 1h da manhã de hoje
    expect(dayName(NOW - 16 * HOUR)).toBe(relDay(-1)); // 23h de ontem: menos de 24 h, mas outro dia
    expect(dayName(NOW - 6 * DAY)).toBe(relDay(-6));
    expect(dayName(NOW - 7 * DAY)).toBe(date(NOW - 7 * DAY));
  });
  it("dayName trata um horário no futuro como hoje", () => {
    freeze();
    expect(dayName(NOW + 2 * DAY)).toBe(relDay(0));
  });
  it("date não tem ano; fullDate tem", () => {
    const t = new Date(2026, 0, 6, 12).getTime();
    expect(date(t)).not.toContain("2026");
    expect(fullDate(t)).toContain("2026");
  });
});

describe("statValue e kda", () => {
  it("mostra participação e parcela do dano em porcentagem", () => {
    expect(statValue("kp", 0.583)).toBe("58.3%");
    expect(statValue("damageShare", 0.2)).toBe("20.0%");
  });
  it("mostra taxas por minuto com uma casa", () => {
    expect(statValue("cs", 6.24)).toBe("6.2");
    expect(statValue("vision", 0.91)).toBe("0.9");
  });
  it("mostra mortes e abates inteiros como inteiros e médias com uma casa", () => {
    expect(statValue("deaths", 7)).toBe("7");
    expect(statValue("deaths", 4.9)).toBe("4.9");
    expect(statValue("takedowns", 13.85)).toBe("13.9");
  });
  it("arredonda o resto para inteiro com separador de milhar", () => {
    expect(statValue("gold", 431.4)).toBe("431");
    expect(statValue("damage", 12345.6)).toBe("12,346");
    expect(statValue("unknown", 0.4)).toBe("0");
  });
  it("kda divide por pelo menos 1 morte", () => {
    expect(kda(5, 0, 3)).toBe("8.00");
    expect(kda(5, 2, 3)).toBe("4.00");
    expect(kda(1, 3, 0)).toBe("0.33");
    expect(kda(0, 0, 0)).toBe("0.00");
  });
});

describe("compact", () => {
  it("mostra até 999 inteiro", () => {
    expect(compact(0)).toBe("0");
    expect(compact(999)).toBe("999");
    expect(compact(-999)).toBe("-999");
    expect(compact(431.4)).toBe("431");
  });
  it("abrevia milhares com uma casa até 100k e sem casa depois", () => {
    expect(compact(1000)).toBe("1.0k");
    expect(compact(12345)).toBe("12.3k");
    expect(compact(-1500)).toBe("-1.5k");
    expect(compact(100000)).toBe("100k");
    expect(compact(123456)).toBe("123k");
  });
});

describe("objectiveList e zoneName", () => {
  it("junta os repetidos, na ordem em que aparecem", () => {
    expect(objectiveList([])).toBe("");
    expect(objectiveList(["baron"])).toBe("Baron");
    expect(objectiveList(["dragon", "tower", "dragon", "tower", "tower"])).toBe("Dragon ×2, Turret ×3");
  });
  it("usa o nome da lane para top e mid e o da zona no resto", () => {
    expect(zoneName("top")).toBe("Top");
    expect(zoneName("middle")).toBe("Mid");
    expect(zoneName("bottom")).toBe("Bot lane");
    expect(zoneName("river")).toBe("River");
    expect(zoneName("enemyJungle")).toBe("Enemy jungle");
  });
});

describe("goldText e chanceText", () => {
  it("põem o sinal e a unidade", () => {
    expect(goldText(-1259)).toBe("−1,259 gold");
    expect(goldText(1520)).toBe("+1,520 gold");
    expect(chanceText(-0.111)).toBe("−11.1% win chance");
    expect(chanceText(0.071)).toBe("+7.1% win chance");
  });
  it("não mostram \"−0\" quando o número arredondado é zero", () => {
    expect(goldText(-0.4)).toBe("+0 gold");
    expect(chanceText(-0.0004)).toBe("+0.0% win chance");
  });
});

const metric = (over: Partial<ReviewMetric>): ReviewMetric => ({
  id: "cs", mine: 6, reference: null, opponent: null, usual: null, lowerBetter: false, verdict: null, ...over,
});

describe("against", () => {
  it("sem base para comparar (nula, zero ou negativa) é empate", () => {
    expect(against(metric({ reference: null }), "reference")).toBe("even");
    expect(against(metric({ reference: 0 }), "reference")).toBe("even");
    expect(against(metric({ reference: -2 }), "reference")).toBe("even");
  });
  it("conta a partir de 12% de diferença", () => {
    expect(against(metric({ mine: 113, reference: 100 }), "reference")).toBe("good");
    expect(against(metric({ mine: 111, reference: 100 }), "reference")).toBe("even");
    expect(against(metric({ mine: 89, reference: 100 }), "reference")).toBe("even");
    expect(against(metric({ mine: 87, reference: 100 }), "reference")).toBe("bad");
  });
  it("inverte quando menos é melhor", () => {
    expect(against(metric({ id: "taken", mine: 80, opponent: 100, lowerBetter: true }), "opponent")).toBe("good");
    expect(against(metric({ id: "taken", mine: 120, opponent: 100, lowerBetter: true }), "opponent")).toBe("bad");
  });
  it("nas mortes, menos de 1,5 de diferença é empate mesmo com proporção grande", () => {
    expect(against(metric({ id: "deaths", mine: 2.4, usual: 1, lowerBetter: true }), "usual")).toBe("even");
    expect(against(metric({ id: "deaths", mine: 7, usual: 5, lowerBetter: true }), "usual")).toBe("bad");
    expect(against(metric({ id: "deaths", mine: 3, usual: 5, lowerBetter: true }), "usual")).toBe("good");
  });
  it("compara com a base pedida", () => {
    const m = metric({ mine: 10, reference: 5, opponent: 20, usual: 10 });
    expect(against(m, "reference")).toBe("good");
    expect(against(m, "opponent")).toBe("bad");
    expect(against(m, "usual")).toBe("even");
  });
});

describe("expected", () => {
  const avg: Averages = { n: 1000, minutes: 30, kills: 5, deaths: 4, assists: 8, gold: 12000, cs: 200, damage: 20000, taken: 30000 };
  it("é o total médio numa partida da duração média", () => {
    expect(expected(avg, "cs", 30)).toBeCloseTo(200);
    expect(expected(avg, "gold", 30)).toBeCloseTo(12000);
    expect(expected(avg, "takedowns", 30)).toBeCloseTo(13);
  });
  it("cresce com a duração pelo expoente de cada número", () => {
    expect(expected(avg, "cs", 60)).toBeCloseTo(200 * 2 ** 0.94);
    expect(expected(avg, "damage", 15)).toBeCloseTo(20000 * 0.5 ** 1.64);
    expect(expected(avg, "deaths", 45)).toBeCloseTo(4 * 1.5 ** 1.18);
  });
  it("é zero sem duração e não divide por zero sem a média de minutos", () => {
    expect(expected(avg, "cs", 0)).toBe(0);
    expect(expected(avg, "cs", -5)).toBe(0);
    expect(Number.isFinite(expected({ ...avg, minutes: 0 }, "cs", 10))).toBe(true);
  });
});

const review = mockReview(2);
const deathAt = (t: number): ReviewDeath => review.deaths.find((d) => d.t === t)!;

describe("lossParts", () => {
  it("lista o que a morte entregou, só o que não é zero", () => {
    expect(lossParts(deathAt(1238000))).toEqual(["kill 555", "~8 minions missed 166", "allies died right after ×2 1,110", "→ Dragon"]);
    expect(lossParts(deathAt(1556000))).toEqual(["~9 minions missed 218", "towers nearby ×1 500"]);
  });
  it("fica vazia quando a morte não custou nada", () => {
    const d = deathAt(342000);
    const zero = { kill: 0, cs: 0, csGold: 0, towers: 0, towerGold: 0, allies: 0, alliesGold: 0, total: 0 };
    expect(lossParts({ ...d, loss: zero, lost: null })).toEqual([]);
  });
});

describe("tipText", () => {
  const tip = (over: Partial<ReviewTip>): ReviewTip => ({ id: "cs", value: 0, target: 0, against: "", times: [], gold: null, chance: null, ...over });

  it("compara a métrica com a média do elo e diz quanto faltou", () => {
    const [title, hint] = tipText(review, tip({ id: "cs", value: 6.2, target: 7.2, against: "reference" }), false);
    expect(title).toBe("CS/min: 6.2 vs 7.2 (Platinum average)");
    // (7,2 − 6,2) CS/min × 26,4 min
    expect(hint).toBe("About 26 CS missing over the game.");
  });
  it("não dá dica num destaque (bom)", () => {
    const [title, hint] = tipText(review, tip({ id: "kp", value: 0.58, target: 0.51, against: "usual" }), true);
    expect(title).toBe("Kill participation: 58.0% vs 51.0% (your average)");
    expect(hint).toBe("");
  });
  it("compara com o oponente de rota", () => {
    expect(tipText(review, tip({ id: "deaths", value: 7, target: 4, against: "opponent" }), false)[0]).toBe("Deaths: 7 vs 4 (lane opponent)");
  });
  it("monta os momentos da partida com os tempos", () => {
    expect(tipText(review, tip({ id: "thrown", value: 0.78, times: [960000] }), false)).toEqual([
      "Win chance reached 78.0% at 16:00, but the game was lost",
      "Check the turning points in the timeline: that is where the lead was lost.",
    ]);
    expect(tipText(review, tip({ id: "objectiveDeaths", value: 2, times: [1238000, 1421000] }), false)[0]).toBe(
      "Enemy took an epic monster within 60 s of your death: 2× (20:38, 23:41)",
    );
    expect(tipText(review, tip({ id: "caught", value: 2, target: 5, times: [702000, 1421000] }), false)[0]).toBe(
      "Caught alone by 2 or more enemies: 2 of 5 deaths (11:42, 23:41)",
    );
  });
  it("nomeia o tipo da morte mais cara", () => {
    expect(tipText(review, tip({ id: "costlyDeath", value: 1210, times: [702000] }), false)).toEqual(["The death that cost the most: 11:42 (ganked)", ""]);
  });
  it("mostra a queda de farm e as sentinelas do oponente", () => {
    expect(tipText(review, tip({ id: "farmDrop", value: 5.04, target: 7.26 }), false)[0]).toBe("CS/min fell from 7.3 (first 15 min) to 5.0");
    expect(tipText(review, tip({ id: "controlWards", target: 3 }), false)[0]).toBe("No Control Wards bought (lane opponent: 3)");
  });
  it("mostra a diferença na rota com sinal e só dá dica quando é ruim", () => {
    expect(tipText(review, tip({ id: "laneGold", value: 1520 }), true)).toEqual(["+1,520 gold against your lane opponent at 15 min", ""]);
    const [title, hint] = tipText(review, tip({ id: "laneCs", value: -24 }), false);
    expect(title).toBe("−24 CS against your lane opponent at 10 min");
    expect(hint).toBe("A gap this big happens in 1 of every 4 lanes.");
  });
  it("tem texto em inglês para todo ponto do exemplo (nenhuma chave crua)", () => {
    for (const x of [...review.tips, ...review.highlights]) {
      for (const s of tipText(review, x, review.highlights.includes(x))) expect(s).not.toMatch(/review\.|\{\w+\}/);
    }
  });
});

describe("placing", () => {
  const base = review.rows[0];
  /** Dez linhas iguais (cinco de cada lado), com mudanças em algumas. */
  const match = (win: boolean, change: Record<number, Partial<ReviewRow>> = {}): Review => ({
    ...review,
    win,
    rows: Array.from({ length: 10 }, (_, i) => ({ ...base, champion: i + 1, ally: i < 5, me: i === 0, ...change[i] })),
  });
  const order = (r: Review) => {
    const p = placing(r);
    return r.rows.map((x) => p.get(x));
  };

  it("dá a cada jogador uma colocação diferente de 1 a 10", () => {
    const p = placing(review);
    expect(p.size).toBe(10);
    expect([...p.values()].sort((a, b) => a - b)).toEqual([1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
    expect([...p.keys()].every((x) => review.rows.includes(x))).toBe(true);
  });
  it("não mexe na ordem das linhas da partida", () => {
    const before = [...review.rows];
    placing(review);
    expect(review.rows).toEqual(before);
  });
  it("com números iguais, quem venceu fica na frente", () => {
    expect(order(match(true))).toEqual([1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
    expect(order(match(false))).toEqual([6, 7, 8, 9, 10, 1, 2, 3, 4, 5]);
  });
  it("quem é melhor em tudo é o MVP, mesmo no time que perdeu", () => {
    const star: Partial<ReviewRow> = {
      kills: base.kills + 10, assists: base.assists + 10, deaths: 0, kp: 0.9, damage: base.damage * 3, gold: base.gold * 2,
      cs: base.cs * 2, vision: base.vision * 2, objectives: base.objectives * 3, taken: base.taken * 2,
    };
    expect(order(match(true, { 7: star }))[7]).toBe(1);
  });
  it("quem é pior em tudo fica em último, mesmo no time que venceu", () => {
    const weak: Partial<ReviewRow> = { kills: 0, assists: 0, deaths: 15, kp: 0, damage: 0, gold: 1000, cs: 0, vision: 0, objectives: 0, taken: 0, mitigated: 0 };
    expect(order(match(true, { 2: weak }))[2]).toBe(10);
  });
  it("só usa as linhas da própria partida (partida curta, sem números)", () => {
    const zero: Partial<ReviewRow> = { kills: 0, deaths: 0, assists: 0, kp: 0, damage: 0, gold: 0, cs: 0, vision: 0, objectives: 0, taken: 0, mitigated: 0 };
    const r: Review = { ...match(false, Object.fromEntries(Array.from({ length: 10 }, (_, i) => [i, zero]))), duration: 0 };
    const p = placing(r);
    expect([...p.values()].every((x) => Number.isInteger(x) && x >= 1 && x <= 10)).toBe(true);
    expect(order(r)).toEqual([6, 7, 8, 9, 10, 1, 2, 3, 4, 5]);
  });
  it("funciona com menos de dez jogadores", () => {
    const r = { ...review, rows: review.rows.slice(0, 6) };
    expect([...placing(r).values()].sort((a, b) => a - b)).toEqual([1, 2, 3, 4, 5, 6]);
  });
});

describe("textWidth", () => {
  afterEach(() => void vi.unstubAllGlobals());
  const stub = (vars: Record<string, string>, ctx: boolean) => {
    const fonts: string[] = [];
    const context = {
      set font(f: string) {
        fonts.push(f);
      },
      measureText: (s: string) => ({ width: s.length * 7.3 }),
    };
    vi.stubGlobal("document", {
      documentElement: {},
      createElement: () => ({ getContext: () => (ctx ? context : null) }),
    });
    vi.stubGlobal("getComputedStyle", () => ({ getPropertyValue: (k: string) => vars[k] ?? "" }));
    return fonts;
  };

  it("mede o maior texto e arredonda para cima, na fonte e na escala do tema", () => {
    const fonts = stub({ "--fs": "1.5", "--font": "Inter" }, true);
    expect(textWidth(["E2", "P4", "M300"], 11)).toBe(30); // 4 × 7,3 = 29,2
    expect(fonts).toEqual(["16.5px Inter"]);
  });
  it("sem variáveis do tema, usa escala 1 e sans-serif", () => {
    const fonts = stub({}, true);
    textWidth(["x"], 12);
    expect(fonts).toEqual(["12px sans-serif"]);
  });
  it("é zero sem textos ou sem canvas", () => {
    stub({}, true);
    expect(textWidth([], 11)).toBe(0);
    stub({}, false);
    expect(textWidth(["Diamond IV"], 11)).toBe(0);
  });
});

const line = (over: Partial<MatchLine>): MatchLine => ({
  id: 1, created: 1_000_000, queue: 420, map: 11, duration: 1800, patch: "16.23", remake: false, win: true, champion: 31, lane: "jungle",
  kills: 5, deaths: 5, assists: 5, cs: 180, gold: 0, damage: 0, taken: 0, vision: 0, level: 0, items: [], spells: [], keystone: 0, subStyle: 0,
  lp: null, detail: null, ...over,
});

describe("championPool", () => {
  it("agrupa por campeão e rota e esconde quem tem menos de 3 partidas", () => {
    const games = [
      ...[1, 2, 3].map((id) => line({ id })),
      ...[4, 5].map((id) => line({ id, champion: 64 })),
      // Mesmo campeão em outra rota: outra linha.
      ...[6, 7, 8].map((id) => line({ id, lane: "top", win: false })),
    ];
    const { rows, all } = championPool(games, 420, null, null);
    expect(rows.map((r) => [r.champion, r.lane, r.games, r.wins, r.losses])).toEqual([[31, "jungle", 3, 3, 0], [31, "top", 3, 0, 3]]);
    // A média é de todas as partidas, inclusive as das linhas escondidas.
    expect(all.games).toBe(8);
    expect(all.wr).toBeCloseTo(5 / 8);
    expect(rows[0].kda).toBe(2);
    expect(rows[0].csMin).toBe(6);
  });
  it("só a fila pedida, no Rift, sem refeitas e dentro das datas", () => {
    const games = [
      line({ id: 1 }), line({ id: 2, queue: 440 }), line({ id: 3, remake: true }), line({ id: 4, map: 12, lane: "" }),
      line({ id: 5, created: 5_000_000 }), line({ id: 6, created: 9_000_000 }),
    ];
    expect(championPool(games, 420, null, null).all.games).toBe(3);
    expect(championPool(games, 440, null, null).all.games).toBe(1);
    // Pelo fim da partida (início + duração): de `from` (fora) até `to` (dentro).
    const end = (created: number) => created + 1800 * 1000;
    expect(championPool(games, 420, end(1_000_000), end(5_000_000)).all.games).toBe(1);
    expect(championPool(games, 420, null, end(1_000_000)).all.games).toBe(1);
    expect(championPool([], 420, null, null)).toEqual({ rows: [], all: { games: 0, wins: 0, losses: 0, wr: 0, kda: 0, csMin: 0, lp: null } });
  });
  it("KDA sem mortes não divide por zero", () => {
    const { rows } = championPool([1, 2, 3].map((id) => line({ id, deaths: 0, kills: 4, assists: 2 })), 420, null, null);
    expect(rows[0].kda).toBe(18);
  });
  it("soma o PdL só das partidas com o aviso", () => {
    const lp = (delta: number) => ({ delta, tier: "GOLD", division: 2, lp: 50 });
    const { rows } = championPool([line({ id: 1, lp: lp(22) }), line({ id: 2, lp: lp(-19) }), line({ id: 3 })], 420, null, null);
    expect(rows[0].lp).toBe(3);
    expect(championPool([1, 2, 3].map((id) => line({ id })), 420, null, null).rows[0].lp).toBeNull();
  });
  it("só colore com 5 partidas e 12% de diferença da sua média", () => {
    const good = [1, 2, 3, 4, 5].map((id) => line({ id, cs: 240 }));
    const rest = [6, 7, 8, 9, 10].map((id) => line({ id, champion: 64, win: false, cs: 150 }));
    const { rows } = championPool([...good, ...rest], 420, null, null);
    expect(rows[0].tone).toEqual({ wr: "up", kda: "", csMin: "up" });
    expect(rows[1].tone).toEqual({ wr: "down", kda: "", csMin: "down" });
    // Com 4 partidas, a mesma diferença fica sem cor.
    const few = championPool([...good.slice(0, 4), ...rest.slice(0, 4)], 420, null, null);
    expect(few.rows.every((r) => !r.tone.wr && !r.tone.csMin)).toBe(true);
    // 10% de diferença: sem cor.
    const close = championPool([...[1, 2, 3, 4, 5].map((id) => line({ id, cs: 190 })), ...[6, 7, 8, 9, 10].map((id) => line({ id, champion: 64, cs: 156 }))], 420, null, null);
    expect(close.rows.map((r) => r.tone.csMin)).toEqual(["", ""]);
  });
});

describe("session", () => {
  const MIN = 60_000;
  // Partida de 30 min que começou `start` minutos depois de T.
  const T = new Date(2026, 11, 8, 22, 0).getTime();
  const at = (id: number, start: number, over: Partial<MatchLine> = {}) => line({ id, created: T + start * MIN, duration: 1800, ...over });
  const lp = (delta: number) => ({ delta, tier: "GOLD", division: 2, lp: 50 });

  it("atravessa a meia-noite enquanto as partidas estão perto uma da outra", () => {
    // 22:00, 22:40, 23:20, 00:05 (do dia seguinte); a última acabou às 00:35.
    const games = [at(4, 125, { lp: lp(-18), win: false }), at(3, 80, { lp: lp(22) }), at(2, 40, { win: false }), at(1, 0)];
    const s = session(games, T + 150 * MIN)!;
    expect(s.games.map((g) => g.id)).toEqual([4, 3, 2, 1]);
    expect([s.wins, s.losses, s.lp]).toEqual([2, 2, 4]);
  });
  it("um intervalo de 60 min encerra a sessão; acabada há 60 min, não há sessão", () => {
    // A 2 acabou aos 30 min; a 3 começou aos 90 (60 min depois): outra sessão.
    const games = [at(3, 90), at(2, 0), at(1, -40)];
    expect(session(games, T + 130 * MIN)!.games.map((g) => g.id)).toEqual([3]);
    expect(session(games, T + 180 * MIN)).toBeNull();
    expect(session(games, T + 179 * MIN)).not.toBeNull();
    expect(session([], T)).toBeNull();
  });
  it("a sequência de derrotas conta só ranqueadas, sem refeitas", () => {
    const games = [
      at(6, 200, { win: false }), at(5, 160, { win: false, queue: 450, map: 12 }), at(4, 120, { win: false, remake: true }),
      at(3, 80, { win: false, queue: 440 }), at(2, 40, { win: false }), at(1, 0, { win: true }),
    ];
    const s = session(games, T + 240 * MIN)!;
    expect(s.streak).toBe(3);
    // A refeita não conta no W–L; a normal (ARAM) conta.
    expect([s.wins, s.losses]).toEqual([1, 4]);
    expect(session(games.slice(0, 1).concat(at(9, 160, { win: true })), T + 240 * MIN)!.streak).toBe(1);
  });
  it("o perfil de exemplo tem uma sessão com 3 derrotas seguidas (`?tela=inicio`)", () => {
    const s = session(mockHome.games, Date.now())!;
    expect([s.games.length, s.wins, s.losses, s.streak]).toEqual([3, 0, 3, 3]);
  });
  it("sessão só de refeitas não aparece", () => {
    expect(session([at(1, 0, { remake: true })], T + 40 * MIN)).toBeNull();
  });
});

describe("hábitos", () => {
  const list = [{ id: "earlyDeaths", games: 6, total: 15 }, { id: "laneCs", games: 3, total: 9 }];
  it("acha o hábito do mesmo ponto da análise", () => {
    expect(habitFor(list, "laneCs")).toEqual({ id: "laneCs", games: 3, total: 9 });
    expect(habitFor(list, "caught")).toBeUndefined();
    expect(habitFor(undefined, "laneCs")).toBeUndefined();
    expect(habitFor([{ id: "caught", games: 0, total: 5 }], "caught")).toBeUndefined();
  });
  it("diz em quantas das últimas partidas ele apareceu", () => {
    expect(habitText(list[0])).toBe("In 6 of your last 15 games");
    expect(habitName("laneCs")).toBe("Behind in CS at 10 min");
  });
  it("a análise de exemplo marca o ponto que se repete", () => {
    const r = mockReview(2);
    const marked = r.tips.filter((x) => habitFor(r.recurring, x.id)).map((x) => x.id);
    expect(marked).toEqual(["laneCs"]);
  });
});

describe("idioma", () => {
  it("segue o idioma escolhido", async () => {
    await setLocale("pt_BR");
    try {
      expect(i18n.tag).toBe("pt-BR");
      expect(queueName(420)).toBe("Solo");
      expect(statValue("cs", 6.24)).toBe("6,2");
      expect(compact(12345)).toBe("12,3k");
    } finally {
      await setLocale("en_US");
    }
  });
});
