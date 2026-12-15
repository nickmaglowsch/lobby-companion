// Perfil, comparação e análise sintéticos para ver as telas no navegador (`npm run dev`,
// `?tela=inicio|partida`). Números inventados.
import type { Compare, DeathKind, DeathTag, Home, Ladder, MatchLine, MatchPlayer, Objective, RankPoint, Review, ReviewDeath, ReviewRow } from "./types";

const DAY = 86_400_000;
const now = Date.now();
const TIERS = ["IRON", "BRONZE", "SILVER", "GOLD", "PLATINUM", "EMERALD", "DIAMOND"];
const rankOf = (p: number) => ({ tier: TIERS[Math.floor(p / 400)], division: 4 - Math.floor((p % 400) / 100), lp: p % 100 });
// Registros de elo antes das partidas do histórico (que ficam nos últimos 6 dias).
const ranks = (start: number, deltas: number[]): RankPoint[] => {
  let p = start;
  return deltas.map((d, i) => {
    p += d;
    const rank = { ...rankOf(p), wins: 30 + Math.ceil(i * 0.55), losses: 28 + Math.floor(i * 0.45) };
    return { t: now - (6.5 + (deltas.length - i) * 0.8) * DAY, rank, points: p };
  });
};
// Elo depois de cada solo do histórico, da mais nova para a mais velha, continuando os registros.
let after = 2006 + 22 + 21 - 19 + 22 + 23 - 19 + 22 + 21 - 19;
const soloLp = (win: boolean) => {
  const delta = win ? 22 : -19;
  const lp = { delta, ...rankOf(after) };
  after -= delta;
  return lp;
};

const CHAMPS = [31, 254, 31, 64, 31, 876, 31, 254, 31, 64, 31, 31, 254, 31];
const ITEMS = [3084, 3047, 3742, 4401, 3065, 2502, 3340];
const games: MatchLine[] = CHAMPS.map((champion, i) => {
  // As 3 primeiras são a sessão de agora (uma atrás da outra), com 3 ranqueadas perdidas seguidas.
  const win = [0, 0, 0, 1, 0, 1, 1, 0, 0, 1, 1, 0, 1, 1][i] === 1;
  const queue = i === 5 ? 450 : i % 4 === 2 ? 440 : 420;
  const rift = queue !== 450;
  return {
    id: i + 1, created: i < 3 ? now - [35, 70, 109][i] * 60_000 : now - (i * 0.45 + 0.1) * DAY, queue, map: rift ? 11 : 12, duration: 1480 + ((i * 271) % 800), patch: "16.23",
    remake: false, win, champion, lane: rift ? "jungle" : "", kills: 3 + ((i * 5) % 9), deaths: 2 + ((i * 3) % 7), assists: 5 + ((i * 7) % 11),
    cs: rift ? 150 + ((i * 37) % 80) : 42, gold: 9800 + ((i * 911) % 5200), damage: 14000 + ((i * 2711) % 15000), taken: 30000, vision: 18 + (i % 14),
    level: 13 + (i % 5), items: ITEMS.map((x, k) => (k > 3 + (i % 3) && k < 6 ? 0 : x)), spells: [4, 11], keystone: 9923, subStyle: 8200,
    lp: queue === 420 ? soloLp(win) : null,
    detail: { kp: 0.44 + ((i * 7) % 30) / 100, damageShare: 0.2, opponent: 64, cs10: 62, goldDiff15: 300, csDiff10: 4 },
  };
});

// Registros do OP.GG (sem vitórias e derrotas): fim e pico das temporadas passadas e o pico do
// começo desta, como o `opgg.rs` junta à evolução. Datas e elos inventados.
const opgg = (daysAgo: number, tier: string, division: number, lp: number): RankPoint => {
  const rank = { tier, division, lp, wins: 0, losses: 0 };
  return { t: now - daysAgo * DAY, rank, points: TIERS.indexOf(tier) * 400 + (4 - Math.min(4, division)) * 100 + lp };
};
const S27_END = now - 800 * DAY;
const S31_END = now - 330 * DAY;

/** Pontos que se repetem nas últimas partidas (`review::recurring`), do mais frequente. */
const HABITS = [{ id: "earlyDeaths", games: 6, total: 15 }, { id: "laneCs", games: 5, total: 14 }, { id: "caught", games: 4, total: 15 }];

export const mockHome: Home = {
  name: "Invocador", tag: "BR1", icon: 29, level: 214,
  ranks: {
    // Ouro → Platina → Esmeralda, como a evolução da temporada que vem do OP.GG.
    solo: [
      opgg(1500, "GOLD", 4, 59), opgg(940, "PLATINUM", 1, 0), opgg(800, "EMERALD", 4, 40),
      opgg(650, "GOLD", 1, 57), opgg(330, "GOLD", 2, 73), opgg(300, "GOLD", 2, 38), opgg(120, "GOLD", 1, 12),
      ...ranks(1580, [0, 22, -19, 21, 23, -18, -20, 22, 24, 21, -17, 22, 20, -19, 23, 22, -18, 21, 24, -19, 22, 23, 21, -18, 24, 22, -20, 23, 21, 24, -19, 22, 25, 21, -18, 23, 24, -21, 22, 23, 20, -19, 24, 22]),
    ],
    flex: [opgg(800, "EMERALD", 4, 54), opgg(560, "EMERALD", 2, 74), opgg(331, "EMERALD", 2, 38), ...ranks(1010, [0, 25, -20, 24, 26, -21, 25, -22, 24])],
  },
  games,
  seasons: [{ id: 15, end: now - 1500 * DAY }, { id: 25, end: now - 940 * DAY }, { id: 27, end: S27_END }, { id: 31, end: S31_END }],
  currentSeason: 33,
  season: {
    id: 23, end: now + 35 * DAY,
    peak: { solo: { tier: "EMERALD", division: 3, lp: 0, wins: 0, losses: 0 }, flex: { tier: "SILVER", division: 1, lp: 0, wins: 0, losses: 0 } },
    lastEnd: { solo: { tier: "GOLD", division: 2, lp: 0, wins: 0, losses: 0 } },
    lastPeak: { solo: { tier: "GOLD", division: 1, lp: 0, wins: 0, losses: 0 } },
  },
  lpGames: games.filter((g) => g.lp).map((g) => ({ t: g.created + g.duration * 1000, queue: g.queue, champion: g.champion, win: g.win, lp: g.lp! })),
  recurring: HABITS,
  // A regra ativa para a próxima partida (a mesma da seleção) e em quantas das partidas com ela foi cumprida.
  rule: { rule: "beforeObjective", games: 4, kept: 2 },
};

export const mockCompare = (ladder: Ladder): Compare =>
  ladder === "flex"
    ? { tier: "gold", games: 4, used: 4, gaps: [] }
    : {
        tier: "platinum", games: 12, used: 12,
        gaps: [
          { id: "cs", mine: 6.1, reference: 6.9, diff: -0.116, error: 0.031, lowerBetter: false, sure: true },
          { id: "gold", mine: 421, reference: 432, diff: -0.025, error: 0.027, lowerBetter: false, sure: false },
          { id: "damage", mine: 712, reference: 688, diff: 0.035, error: 0.061, lowerBetter: false, sure: false },
          { id: "takedowns", mine: 0.56, reference: 0.49, diff: 0.143, error: 0.055, lowerBetter: false, sure: true },
          { id: "deaths", mine: 0.219, reference: 0.181, diff: 0.21, error: 0.072, lowerBetter: true, sure: true },
        ],
      };

/** O resto da linha do placar: estatísticas e a evolução minuto a minuto. */
const more = (i: number, ally: boolean): Omit<ReviewRow, "champion" | "lane" | "ally" | "me" | "level" | "kills" | "deaths" | "assists" | "cs" | "gold" | "damage" | "vision" | "items"> => {
  const bump = ally ? 1 : 1.06;
  const damage = [17200, 15800, 24100, 26800, 8300][i] + (ally ? 0 : 900);
  const magic = Math.round(damage * [0.12, 0.71, 0.86, 0.05, 0.64][i]);
  const trueDamage = Math.round(damage * [0.06, 0.18, 0.02, 0.01, 0.03][i]);
  const path = (end: number, curve: number) => Array.from({ length: 27 }, (_, m) => Math.round(end * (m / 26) ** curve * (1 + Math.sin(m * 1.7 + i * 2) * 0.05 * (m < 26 ? 1 : 0)))).reduce<number[]>((a, v) => [...a, Math.max(v, a.at(-1) ?? 0)], []);
  return {
    spells: [4, [14, 11, 14, 6, 14][i]], keystone: 9923, subStyle: [8400, 8200, 8200, 8300, 8200][i],
    kp: [0.35, 0.58, 0.5, 0.58, 0.62][i] * (ally ? 1 : 0.94),
    taken: Math.round([31200, 34800, 18100, 17400, 22600][i] * bump), mitigated: Math.round([28400, 39100, 8700, 7900, 21500][i] * bump),
    heal: [5200, 12400, 2100, 4300, 3800][i], physical: damage - magic - trueDamage, magic, trueDamage,
    spree: [2, 3, 4, 5, 0][i], multi: [1, 2, 2, 3, 1][i], cc: [18, 34, 12, 9, 41][i],
    wards: [9, 8, 7, 8, 27][i], wardsKilled: [2, 4, 3, 2, 8][i], controlWards: [2, 3, 1, 1, 7][i],
    goldSpent: [10400, 10900, 11700, 12800, 7600][i] + (ally ? 0 : 400), objectives: [6200, 21400, 4100, 11800, 1900][i] + (ally ? 0 : 3400), turrets: [3100, 1850, 2400, 5200, 600][i] + (ally ? 0 : 900),
    series: { gold: path([10900, 11400, 12100, 13300, 7900][i] * bump, 1.12 + i * 0.03), cs: path([188, 171, 203, 214, 31][i] * bump, 0.98 + i * 0.02), level: path(14 + i % 3, 0.72).map((x) => Math.max(1, x)) },
  };
};

const LANES = ["top", "jungle", "middle", "bottom", "support"];
const row = (champion: number, i: number, ally: boolean): ReviewRow => ({
  champion, lane: LANES[i], ally, me: ally && i === 1, level: 14 + ((i * 3 + (ally ? 1 : 0)) % 4),
  kills: [4, 6, 7, 8, 1][i] + (ally ? 0 : -1), deaths: [5, 7, 4, 5, 6][i], assists: [5, 9, 6, 7, 15][i],
  cs: [188, 171, 203, 214, 31][i] - (ally ? 8 : 0), gold: [10900, 11400, 12100, 13300, 7900][i] + (ally ? 0 : 500),
  damage: [17200, 15800, 24100, 26800, 8300][i] + (ally ? 0 : 900), vision: [17, 24, 19, 16, 52][i], items: ITEMS.map((x, k) => (i === 4 && k > 3 && k < 6 ? 0 : x)),
  ...more(i, ally),
});

const gold = [0, 0, -100, 200, 350, 700, 900, 600, 1100, 1900, 1500, 800, 400, 900, 1600, 2400, 3100, 2700, 1900, 900, -300, -1500, -900, -2100, -3600, -5200, -7400];
const FOE = [64, 14, 99, 222, 412];
const MATE = [266, 31, 245, 901, 887];

/** Quanto o elo pesa nas médias do mock (Platina = 1). */
const TIER_SCALE: Record<string, number> = { iron: 0.72, bronze: 0.78, silver: 0.85, gold: 0.92, platinum: 1, emerald: 1.05, diamond: 1.1, master: 1.16, grandmaster: 1.2, challenger: 1.24 };
/** Uma morte do mock: `l` = [abate, CS, ouro do CS, torres, ouro das torres, aliados, ouro dos aliados]; `tags` = a
 *  causa e `gold` = o ouro no bolso no minuto antes (null sem o dado). */
const death = (
  t: number, zone: string, x: number, y: number, kind: DeathKind, level: number, killers: number[], allies: number, lost: Objective | null, l: number[], chance: number,
  tags: DeathTag[], gold: number | null,
): ReviewDeath => {
  const [kill, cs, csGold, towers, towerGold, fallen, alliesGold] = l;
  const loss = { kill, cs, csGold, towers, towerGold, allies: fallen, alliesGold, total: kill + csGold + towerGold + alliesGold };
  return { t, zone, x, y, kind, level, killers, allies, caught: kind === "ganked" || kind === "caught", lost, loss, chance, tags, gold };
};

/** Forma do CS da selva (`CS` de `versus.rs`): [minuto, parte de uma partida de 30 min]. */
const JUNGLE_CS = [[0, 0], [5, 0.167], [8, 0.268], [10, 0.338], [12, 0.407], [15, 0.516], [20, 0.691], [25, 0.856], [30, 1.003]];
/** CS da média no minuto `m` de uma partida de `end` minutos com `total` (o `versus::cs_along` do mock). */
const jungleCs = (total: number, m: number, end: number) => {
  const share = (x: number) => {
    const i = Math.max(0, JUNGLE_CS.findLastIndex(([t]) => t <= x));
    const [[a, ya], [b, yb]] = [JUNGLE_CS[Math.min(i, JUNGLE_CS.length - 2)], JUNGLE_CS[Math.min(i + 1, JUNGLE_CS.length - 1)]];
    return ya + ((yb - ya) * (x - a)) / (b - a);
  };
  return (total * share(Math.min(m, end))) / share(end);
};

export const mockReview = (id: number, tier: string | null = null): Review => {
  const k = TIER_SCALE[tier ?? "platinum"] ?? 1;
  const g = games.find((x) => x.id === id) ?? games[0];
  const rift = g.map === 11;
  const m = (id: string, mine: number, base: number | null, opponent: number | null, usual: number | null, verdict: "good" | "even" | "bad" | null) => {
    // A referência acompanha o elo escolhido, e o veredito com ela.
    const lowerBetter = id === "deaths";
    const reference = base === null ? null : lowerBetter ? base / k : base * k;
    const gain = reference ? (mine / reference - 1) * (lowerBetter ? -1 : 1) : 0;
    const v = reference ? (gain >= 0.12 ? "good" : gain <= -0.12 ? "bad" : "even") : verdict;
    return { id, mine, reference, opponent, usual, lowerBetter, verdict: v };
  };
  const win = id === 1 ? false : g.win;
  return {
    id: g.id, queue: g.queue, rift, created: g.created, duration: 1584, patch: "16.23", win, blue: true, champion: 31, lane: rift ? "jungle" : "", opponent: rift ? 14 : 0,
    lp: g.lp ? { ...g.lp, delta: -19 } : null,
    reference: rift
      ? {
          tier: tier ?? "platinum",
          averages: { n: Math.round(41200 / k ** 6), minutes: 29.6, kills: 5.1 * k, deaths: 4.9 / k, assists: 8.7 * k, gold: 12600 * k, cs: 213 * k, damage: 20750 * k, taken: 31000 },
          pageUrl: `https://lolalytics.com/lol/chogath/build/?tier=${tier ?? "platinum"}&lane=jungle&patch=30`,
        }
      : null,
    usualGames: 12,
    metrics: [
      m("cs", 6.2, 7.2, 6.8, 6.6, "bad"), m("gold", 431, 426, 451, 418, "even"), m("damage", 598, 701, 632, 640, "bad"), m("deaths", 7, 4.9, 4, 5.4, "bad"),
      m("takedowns", 15, 13.8, 13, 14.2, "even"), m("kp", 0.58, null, 0.46, 0.51, "good"), m("damageShare", 0.171, null, 0.19, 0.2, "bad"),
      m("vision", 0.91, null, 1.05, 0.88, "even"), m("objectives", 21400, null, 34100, null, "bad"), m("turrets", 1850, null, 3400, null, "bad"),
    ].filter((x) => rift || !["cs", "vision", "objectives", "turrets"].includes(x.id)),
    tips: rift
      ? [
          { id: "objectiveDeaths", value: 2, target: 0, against: "", times: [1238000, 1421000], gold: -3530, chance: -0.162 },
          { id: "deaths", value: 7, target: 4.9, against: "reference", times: [], gold: -6120, chance: -0.231 },
          { id: "laneCs", value: -24, target: 0, against: "", times: [], gold: -480, chance: -0.021 },
          { id: "costlyDeath", value: 1210, target: 0, against: "", times: [702000], gold: -1210, chance: -0.064 },
          { id: "cs", value: 6.2, target: 7.2, against: "reference", times: [], gold: -580, chance: -0.028 },
        ]
      : [],
    highlights: rift
      ? [
          { id: "laneGold", value: 1520, target: 0, against: "", times: [], gold: 1520, chance: 0.071 },
          { id: "kp", value: 0.58, target: 0.51, against: "usual", times: [], gold: null, chance: null },
        ]
      : [],
    points: gold.map((x, i) => ({
      t: i * 60000, win: rift ? 1 / (1 + Math.exp(-x / 2400)) : null, teamGold: x, laneGold: rift ? Math.round(x * 0.35 + ((i * 97) % 300)) : null,
      referenceCs: rift ? jungleCs(213 * k * (26.4 / 29.6) ** 0.94, i, 26.4) : null,
    })),
    marks: rift
      ? [
          { t: 420000, kind: "grubs", ally: true }, { t: 520000, kind: "dragon", ally: true }, { t: 860000, kind: "herald", ally: true },
          { t: 905000, kind: "dragon", ally: true }, { t: 1262000, kind: "dragon", ally: false }, { t: 1452000, kind: "baron", ally: false }, { t: 1530000, kind: "inhibitor", ally: false },
        ]
      : [],
    kills: [310000, 455000, 880000],
    deaths: rift
      ? [
          death(342000, "river", 4700, 10100, "skirmish", 6, [64, 14], 1, null, [450, 3.1, 62, 0, 0, 1, 450], -0.021, ["firstInFight"], 380),
          death(702000, "enemyJungle", 10400, 6300, "ganked", 9, [14, 99], 0, null, [495, 6.4, 128, 1, 500, 0, 0], -0.064, ["overextended", "greedy"], 1450),
          death(1238000, "middle", 7600, 7300, "teamfight", 13, [99, 222, 412], 2, "dragon", [555, 7.9, 166, 0, 0, 2, 1110], -0.092, ["behind", "beforeObjective"], 620),
          death(1421000, "allyJungle", 3900, 8000, "caught", 14, [222, 412], 0, "baron", [570, 8.6, 206, 0, 0, 0, 0], -0.070, ["beforeObjective"], null),
          death(1556000, "allyBase", 2300, 2600, "executed", 15, [], 2, null, [0, 9.1, 218, 1, 500, 0, 0], -0.011, [], 90),
        ]
      : [],
    swings: rift
      ? [
          { from: 840000, to: 930000, before: 0.55, after: 0.71, kills: 3, deaths: 1, died: false, taken: ["herald", "dragon"], lost: [] },
          { from: 1190000, to: 1280000, before: 0.58, after: 0.35, kills: 1, deaths: 4, died: true, taken: [], lost: ["dragon", "tower", "tower"] },
          { from: 1400000, to: 1490000, before: 0.32, after: 0.14, kills: 0, deaths: 3, died: true, taken: [], lost: ["baron"] },
        ]
      : [],
    rows: [...MATE.map((c, i) => row(c, i, true)), ...FOE.map((c, i) => row(c, i, false))].map((x) => (rift ? x : { ...x, lane: "", cs: 40 })),
    mine: { kills: 26, gold: 55600, towers: 4, dragons: 2, barons: 0, heralds: 1, grubs: 3, bans: [238, 157, 55, 350, 141] },
    theirs: { kills: 27, gold: 63000, towers: 9, dragons: 2, barons: 1, heralds: 0, grubs: 0, bans: [122, 11, 53, 69, 84] },
    recurring: rift ? HABITS : [],
    // O primeiro ponto: as duas mortes dele vieram antes de um objetivo, então a regra é a da causa.
    focus: rift ? { tip: "objectiveDeaths", rule: "beforeObjective", times: [1238000, 1421000] } : null,
    // Pela curva `gold`: subiu nas rotas (0 → +1.600), caiu 6.800 no meio (14 → 25 min) e 2.200 no fim.
    lostPhase: rift && !win ? { phase: "mid", gold: -6800 } : null,
    // A luta das 18:25 longe (sem você entre quem matou ou morreu); o dragão e o Barão com você morto (mortes das 20:38 e 23:41).
    missed: rift
      ? [
          { t: 1105000, kind: "fight", objective: null, dead: false, distance: 6240 },
          { t: 1262000, kind: "objective", objective: "dragon", dead: true, distance: 0 },
          { t: 1452000, kind: "objective", objective: "baron", dead: true, distance: 0 },
        ]
      : [],
    // A primeira morte, a luta das 20:00 (a virada que mais custou) e o primeiro objetivo do inimigo (o dragão das 21:02).
    replay: rift ? [{ t: 342000, kind: "firstDeath" }, { t: 1262000, kind: "firstObjectiveLost" }, { t: 1200000, kind: "costliestFight" }] : [],
    // Inventado para o selo aparecer no navegador (a curva do mock fica perto dos 50% em pouco mais da metade).
    close: rift,
    // Morrer cedo era o hábito: 2 mortes antes dos 15 (o corte da selva é 3), cumpriu.
    rule: rift ? { rule: "earlyDeaths", kept: true, games: 5, keptGames: 3 } : null,
  };
};

/** Jogadores do placar: nomes inventados; um perfil fechado (sem nada) e um escondido pelo jogo. */
export async function mockMatchPlayers(id: number): Promise<MatchPlayer[]> {
  await new Promise((r) => setTimeout(r, 600));
  const names = ["Pedra Lunar", "Você Mesmo", "Brisa do Norte", "Chá Gelado", "Raio Laranja", "Um Nome Bem Comprido Aqui", "Folha Seca", "Maré Alta", "Vento Sul"];
  const tiers = ["GOLD", "PLATINUM", "EMERALD", "SILVER", "PLATINUM", "DIAMOND", "GOLD", "EMERALD", "PLATINUM"];
  return mockReview(id).rows.map((x, i): MatchPlayer => {
    const hidden = i === 3 || i === 8;
    const name = x.me ? "Invocador#BR1" : `${names[i % names.length]}#BR1`;
    return {
      champion: x.champion, ally: x.ally, me: x.me,
      name: hidden ? null : name,
      opgg: hidden ? null : `https://op.gg/lol/summoners/br/${encodeURIComponent(name.replace("#", "-"))}`,
      scout: hidden ? null : {
        championId: x.champion, hidden: false, loading: false,
        solo: i === 6 ? null : { tier: tiers[i % tiers.length], division: 1 + (i % 4), lp: 10 * i, wins: 40 + i, losses: x.me ? 37 : 0 },
        flex: null, streak: 0, games: i % 3 === 0 ? 9 : 1, wins: 5, recent: 20, recentWins: 8 + i, mastery: 50_000 * (i + 1),
        habit: i % 3 === 0 ? "main" : i === 4 ? "new" : null, offRole: i === 2 ? "bottom" : null, season: null,
      },
    };
  });
}
