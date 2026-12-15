// Dados sintéticos para ver a interface no navegador (`npm run dev`), fora do Tauri.
// Números inventados: não redistribuímos dados do lolalytics.
import { query } from "./env";
import type { Assets, Augment, BackupStatus, Cards, Composition, GamePlan, HistoryPlan, Lineup, MatchupRecord, OverlayFrame, OwnPage, Settings, Snapshot, TierList, UpdateInfo } from "./types";

const item = (name: string, categories: string[] = []) => ({ name, icon: "", categories });

export const mockAssets: Assets = {
  champions: {
    "31": { id: 31, name: "Cho'Gath", alias: "Chogath" }, "62": { id: 62, name: "Wukong", alias: "MonkeyKing" },
    "234": { id: 234, name: "Viego", alias: "Viego" }, "122": { id: 122, name: "Darius", alias: "Darius" },
    "876": { id: 876, name: "Lillia", alias: "Lillia" }, "99": { id: 99, name: "Lux", alias: "Lux" },
    "64": { id: 64, name: "Lee Sin", alias: "LeeSin" }, "60": { id: 60, name: "Elise", alias: "Elise" },
    "19": { id: 19, name: "Warwick", alias: "Warwick" }, "14": { id: 14, name: "Sion", alias: "Sion" },
    "254": { id: 254, name: "Vi", alias: "Vi" }, "59": { id: 59, name: "Jarvan IV", alias: "JarvanIV" },
    "91": { id: 91, name: "Talon", alias: "Talon" }, "104": { id: 104, name: "Graves", alias: "Graves" },
    "266": { id: 266, name: "Aatrox", alias: "Aatrox" }, "245": { id: 245, name: "Ekko", alias: "Ekko" },
    "901": { id: 901, name: "Smolder", alias: "Smolder" }, "887": { id: 887, name: "Gwen", alias: "Gwen" },
    "121": { id: 121, name: "Kha'Zix", alias: "Khazix" }, "412": { id: 412, name: "Thresh", alias: "Thresh" },
    "222": { id: 222, name: "Jinx", alias: "Jinx" },
  },
  items: {
    "1102": item("Filhote de Brasa", ["Jungle"]), "2003": item("Poção de Vida", ["Consumable"]), "3009": item("Botas da Rapidez", ["Boots"]),
    "3111": item("Passos de Mercúrio", ["Boots", "SpellBlock"]), "3047": item("Botas Galvanizadas de Aço", ["Armor", "Boots"]),
    "3084": item("Coração de Aço", ["Health"]), "3152": item("Cinto-foguete Hextec", ["SpellDamage"]),
    "3742": item("Couraça do Defunto", ["Health", "Armor"]), "4401": item("Força da Natureza", ["Health", "SpellBlock"]),
    "3075": item("Armadura de Espinhos", ["Health", "Armor"]), "6665": item("Jak'Sho", ["Health", "Armor", "SpellBlock"]),
    "2502": item("Égide Imperecível", ["Health", "Armor"]), "1028": item("Cristal de Rubi", ["Health"]), "1001": item("Botas", ["Boots"]),
    "1011": item("Cinto do Gigante", ["Health"]), "3065": item("Semblante Espiritual", ["Health", "SpellBlock"]),
    "3068": item("Égide de Fogo Solar", ["Health", "Armor"]), "3340": item("Sentinela Invisível", ["Trinket"]),
    "3020": item("Sapatos do Feiticeiro", ["Boots", "MagicPenetration"]), "4645": item("Chama-Sombria", ["SpellDamage", "MagicPenetration"]),
    "3089": item("Capuz da Morte de Rabadon", ["SpellDamage"]), "3076": item("Colete de Espinhos", ["Armor"]),
  },
  perks: Object.fromEntries([9923, 8112, 8128, 8126, 8139, 8143, 8140, 8136, 8106, 8135, 8224, 8226, 8234, 8233, 8236, 8237,
    5008, 5005, 5007, 5010, 5001, 5011, 5013, 8446, 8242, 8214, 8229, 8230, 8275, 8210, 8232, 8437, 8439, 8465, 8463, 8401,
    8429, 8444, 8473, 8451, 8453].map((id) => [String(id), item(`Runa ${id}`)])),
  styles: [
    { id: 8100, name: "Dominação", icon: "", perks: [9923, 8112, 8128, 8126, 8139, 8143, 8140, 8136, 8106, 8135],
      slots: [[9923, 8112, 8128], [8126, 8139, 8143], [8140, 8136], [8106, 8135]] },
    { id: 8200, name: "Feitiçaria", icon: "", perks: [8214, 8229, 8230, 8224, 8226, 8275, 8210, 8234, 8233, 8237, 8232, 8236],
      slots: [[8214, 8229, 8230], [8224, 8226, 8275], [8210, 8234, 8233], [8237, 8232, 8236]] },
    { id: 8400, name: "Determinação", icon: "", perks: [8437, 8439, 8465, 8446, 8463, 8401, 8429, 8444, 8473, 8451, 8453, 8242],
      slots: [[8437, 8439, 8465], [8446, 8463, 8401], [8429, 8444, 8473], [8451, 8453, 8242]] },
  ],
  spells: { "4": item("Flash"), "11": item("Golpear"), "6": item("Fantasma"), "14": item("Incendiar") },
  shardSlots: [[5008, 5005, 5007], [5008, 5010, 5001], [5011, 5013, 5001]],
};

const st = (pr: number, wr: number, n: number) => ({ pr, wr, n });
const days = Array.from({ length: 30 }, (_, i) => `2026-10-${String(i + 1).padStart(2, "0")}`);

const row = (id: number, wr: number, pr: number, n: number) => ({ id, wr, pr, n });

export const mockSnapshot: Snapshot = {
  connected: true,
  phase: "ChampSelect",
  inChampSelect: true,
  banning: false,
  locked: true,
  canBan: false,
  canPick: false,
  myChampion: 31,
  championId: 31,
  lane: "jungle",
  loading: false,
  coreChoice: null,
  pageUrl: "https://lolalytics.com/lol/chogath/build/?tier=emerald_plus&lane=jungle",
  warning: null,
  error: null,
  import: {
    runes: { ok: true, msg: "página criada" },
    items: { ok: true, msg: "conjunto gravado (9 blocos)" },
    spells: { ok: false, msg: "fora da seleção de campeões" },
  },
  mode: "rift",
  cards: null,
  bench: null,
  locale: "pt_BR",
  borderlessSwitched: false,
  jungleTimers: true,
  postGame: 0,
  lineup: null,
  liveRule: null,
  vsChampionId: 0,
  vsLane: null,
  enemyPicks: [234, 122, 876, 62],
  allyPicks: [31, 99],
  bans: {
    loading: false,
    basedOn: [{ championId: 31, lane: "jungle", me: true }, { championId: 99, lane: "middle", me: false }],
    picks: [
      { championId: 876, gain: 0.21, tier: null, reasons: [{ allyChampionId: 31, lane: "jungle", wr: 46.1, baseWr: 53.3, n: 900 }] },
      { championId: 62, gain: 0.12, tier: null, reasons: [
        { allyChampionId: 31, lane: "jungle", wr: 49.0, baseWr: 53.3, n: 700 },
        { allyChampionId: 99, lane: "middle", wr: 48.2, baseWr: 51.0, n: 300 },
      ] },
      { championId: 266, gain: 0.11, tier: null, reasons: [{ allyChampionId: 31, lane: "top", wr: 49.2, baseWr: 53.3, n: 640 }] },
      { championId: 245, gain: 0.10, tier: null, reasons: [{ allyChampionId: 31, lane: "jungle", wr: 49.0, baseWr: 53.3, n: 520 }] },
      { championId: 901, gain: 0.08, tier: null, reasons: [{ allyChampionId: 99, lane: "bottom", wr: 48.1, baseWr: 51.0, n: 410 }] },
    ],
    note: null,
    byTier: false,
    lane: null,
    pageUrl: null,
    laneFor: { championId: 31, lane: "jungle", me: true },
    lanePicks: [
      { championId: 234, gain: 0.09, tier: null, reasons: [{ allyChampionId: 31, lane: "jungle", wr: 49.5, baseWr: 53.3, n: 1500 }] },
      { championId: 59, gain: 0.05, tier: null, reasons: [{ allyChampionId: 31, lane: "jungle", wr: 52.0, baseWr: 53.3, n: 2100 }] },
      { championId: 91, gain: 0.04, tier: null, reasons: [{ allyChampionId: 31, lane: "jungle", wr: 51.2, baseWr: 53.3, n: 900 }] },
      { championId: 254, gain: 0.04, tier: null, reasons: [{ allyChampionId: 31, lane: "jungle", wr: 52.1, baseWr: 53.3, n: 1800 }] },
      { championId: 104, gain: 0.03, tier: null, reasons: [{ allyChampionId: 31, lane: "jungle", wr: 52.4, baseWr: 53.3, n: 1400 }] },
    ],
    laneNote: null,
    metric: "wpa",
  },
  picks: {
    loading: false,
    lane: "jungle",
    pool: "mastery",
    metric: "wpa",
    enemies: [234, 122],
    allies: [{ championId: 99, lane: "middle", me: false }],
    blind: false,
    note: null,
    pageUrl: "https://lolalytics.com/lol/tierlist/?tier=emerald_plus&lane=jungle",
    suggestions: [
      { championId: 19, total: 3.1, base: 1.4, wr: 53.1, games: 30000, mastery: 98000, adds: null, parts: [
        { kind: "counter", championId: 234, lane: "jungle", delta: 1.2, wr: 52.4, n: 1500 },
        { kind: "synergy", championId: 99, lane: "middle", delta: 0.6, wr: 55.0, n: 300 },
        { kind: "counter", championId: 122, lane: "top", delta: -0.1, wr: 50.2, n: 400 },
      ] },
      { championId: 31, total: 2.2, base: 1.9, wr: 53.5, games: 60000, mastery: 580000, adds: null, parts: [
        { kind: "synergy", championId: 99, lane: "middle", delta: 0.5, wr: 56.1, n: 420 },
        { kind: "counter", championId: 234, lane: "jungle", delta: -0.2, wr: 50.8, n: 1200 },
      ] },
      { championId: 121, total: 1.1, base: 1.0, wr: 52.6, games: 41000, mastery: 45000, adds: "physical", parts: [
        { kind: "counter", championId: 122, lane: "top", delta: 0.3, wr: 51.9, n: 900 },
        { kind: "counter", championId: 234, lane: "jungle", delta: -0.2, wr: 50.1, n: 2000 },
      ] },
      { championId: 254, total: 0.8, base: 1.1, wr: 52.7, games: 52000, mastery: 30000, adds: "physical", parts: [
        { kind: "synergy", championId: 99, lane: "middle", delta: 0.2, wr: 53.8, n: 700 },
        { kind: "counter", championId: 234, lane: "jungle", delta: -0.5, wr: 49.6, n: 2300 },
      ] },
      { championId: 60, total: 0.4, base: 1.3, wr: 52.9, games: 39000, mastery: 12000, adds: null, parts: [
        { kind: "counter", championId: 234, lane: "jungle", delta: -0.9, wr: 49.0, n: 1700 },
      ] },
    ],
  },
  synergy: {
    championId: 31,
    lane: "jungle",
    baseWr: 53.5,
    pageUrl: "https://lolalytics.com/lol/chogath/build/?tier=emerald_plus&lane=jungle",
    lines: [{ allyChampionId: 99, lane: "middle", wr: 55.0, delta: 0.8, n: 300 }],
  },
  build: {
    slug: "chogath", lane: "jungle", aram: false, patch: "16.23", wr: 53.3, pr: 5.1, br: 7.0, n: 14000, rank: 7, rankTotal: 79,
    runesPick: { primary: [9923, 8126, 8140, 8106], secondary: [8224, 8234], shards: [5008, 5010, 5001], wr: 53.4, n: 13000 },
    runesWin: { primary: [9923, 8126, 8140, 8106], secondary: [8446, 8242], shards: [5005, 5008, 5013], wr: 54.2, n: 900 },
    spells: [{ ids: ["4", "11"], wr: 53.4, pr: 98.8, n: 13100 }, { ids: ["6", "11"], wr: 53.3, pr: 1.1, n: 150 }],
    skillPriority: [{ ids: ["E", "Q", "W"], wr: 54.1, pr: 78, n: 10000 }],
    skillOrder: "EQWEEREQEQRQQWW",
    startSets: [{ ids: ["1102", "2003"], wr: 51.8, pr: 32.7, n: 4300 }, { ids: ["1102"], wr: 53.6, pr: 27.2, n: 3600 }],
    boots: [row(3009, 55.4, 58.6, 7800), row(3111, 51.7, 19.3, 2500), row(3047, 51.6, 18.7, 2480)],
    slots: [
      [row(3084, 53.3, 69, 9700), row(3152, 53.1, 27, 3800), row(3742, 58.7, 1, 143)],
      [row(3742, 55.6, 52, 7300), row(4401, 53.4, 9, 1300)],
      [row(4401, 59.5, 30, 3100), row(3742, 61.3, 16, 1600), row(3075, 52.7, 12, 1200)],
      [row(4645, 60.4, 22, 1050), row(3075, 59.9, 20, 980), row(6665, 63.0, 18, 890), row(4401, 61.9, 14, 690)],
      [row(3089, 64.8, 18, 340), row(6665, 67.6, 15, 300), row(2502, 61.2, 14, 290), row(3075, 58.6, 12, 150)],
    ],
    lanes: [["jungle", 60], ["top", 32], ["middle", 5.5], ["support", 2]],
    vs: null,
    core: [
      { ids: ["3084", "3009", "3742"], wr: 56.1, pr: 9.8, n: 1370 },
      { ids: ["3068", "3047", "2502"], wr: 57.3, pr: 6.1, n: 850 },
      { ids: ["3152", "3020", "4645"], wr: 54.9, pr: 4.1, n: 560 },
    ],
    // `fit.rs` (`CoreFit`): os dois primeiros são de tanque; o 3º, de AP.
    coreFit: [
      { style: "tank", fit: [3084, 3742, 4401, 3075, 6665, 2502, 3065, 3068], off: [3152, 4645, 3089] },
      { style: "tank", fit: [3084, 3742, 4401, 3075, 6665, 2502, 3065, 3068], off: [3152, 4645, 3089] },
      { style: "ap", fit: [3152, 4645, 3089], off: [] },
    ],
    winningItems: [row(3065, 63.5, 3, 420), row(6665, 63.0, 18, 890), row(3075, 59.9, 20, 980), row(3742, 58.7, 1, 143)],
    earlyItems: [row(1028, 53.9, 70, 9800), row(1001, 54.6, 55, 7700), row(1011, 53.6, 54, 7500), row(3340, 50.1, 90, 12000)],
    skill6: [{ ids: ["E", "Q", "W", "E", "E", "R"], wr: 53.6, pr: 41, n: 5700 }, { ids: ["Q", "E", "W", "E", "E", "R"], wr: 55.4, pr: 12, n: 1680 }],
    skill10: [{ ids: ["E", "Q", "W", "E", "E", "R", "E", "Q", "E", "Q"], wr: 54.0, pr: 33, n: 4600 }],
    runeStats: {
      primary: { "9923": st(70, 53.4, 9800), "8112": st(18, 52.1, 2500), "8128": st(12, 51.0, 1700),
        "8126": st(55, 53.0, 7700), "8139": st(40, 55.6, 5600), "8143": st(5, 50.2, 700),
        "8140": st(60, 53.5, 8400), "8136": st(40, 53.1, 5600), "8106": st(70, 53.3, 9800), "8135": st(30, 52.9, 4200),
        "5008": st(60, 53.2, 8400), "5005": st(35, 53.9, 4900), "5007": st(5, 52.0, 700),
        "5001": st(88, 53.4, 12300), "5011": st(8, 52.8, 1100), "5013": st(4, 54.0, 560) },
      secondary: { "8224": st(30, 53.5, 4200), "8226": st(25, 53.0, 3500), "8234": st(28, 53.4, 3900),
        "8233": st(20, 52.0, 2800), "8236": st(15, 53.2, 2100), "8237": st(2, 51.0, 280) },
      flex: { "5008": st(80, 53.4, 11200), "5010": st(12, 53.1, 1700), "5001": st(8, 54.4, 1100) },
    },
    trend: {
      dates: days,
      wr: days.map((_, i) => 52.4 + Math.sin(i / 3) * 0.8 + i * 0.03),
      wrs: days.map((_, i) => 52.4 + Math.sin(i / 4) * 0.4 + i * 0.03),
      n: days.map((_, i) => (i === 29 ? 120 : 480)),
      wrLast7: 53.4,
      wrPeriod: 52.9,
    },
    damage: { physical: 3100, magic: 14200, true: 2600 },
    general: null,
  },
};

export const mockComposition: Composition = {
  allies: { physical: 0, magic: 2, mixed: 0, unknown: 0, physicalShare: 0, magicShare: 1 },
  enemies: { physical: 3, magic: 1, mixed: 0, unknown: 0, physicalShare: 0.75, magicShare: 0.25 },
  types: { "31": "magic", "99": "magic", "234": "physical", "122": "physical", "876": "magic", "62": "physical" },
  need: "armor",
  items: [
    { id: 3742, wr: 55.6, pr: 52, n: 7300, slot: "2º item" },
    { id: 3075, wr: 52.7, pr: 12, n: 1200, slot: "3º item" },
    { id: 6665, wr: 63.0, pr: 18, n: 890, slot: "4º item" },
  ],
  note: "Dano inimigo concentrado: armadura ajuda. No seu build, Couraça do Defunto tem WR 55,6%.",
};

/** Seu histórico contra os inimigos do mock (números inventados). */
export const mockMatchups: MatchupRecord[] = [
  { championId: 234, games: 5, wins: 2, csDiff10: -6.4, goldDiff15: -380, sameChampion: 3 },
  { championId: 876, games: 2, wins: 2, csDiff10: 8, goldDiff15: 510, sameChampion: 0 },
];

/** Plano de jogo do mock: o seu time é mais forte cedo, o inimigo escala (números inventados). */
export const mockGamePlan: GamePlan = {
  allies: [1.8, 0.4, -1.6], enemies: [-1.2, 0.1, 1.9], allyCount: 3, enemyCount: 4, best: "early", worst: "late", preliminary: false, allyTanks: 1, enemyTanks: 0,
};
/** Com poucos campeões (`&plano=preliminar`): só os números, sem conselho. */
export const mockGamePlanPreliminary: GamePlan = { ...mockGamePlan, allyCount: 2, best: null, worst: null, preliminary: true };

/** "Seu plano" do mock: dois hábitos, um corrigido, a janela de risco, o rio, a causa e as emboscadas (números inventados). */
export const mockHistoryPlan: HistoryPlan = {
  lane: "jungle", games: 20, deaths: 94,
  habits: [
    { id: "earlyDeaths", games: 9, total: 20, fixed: false },
    { id: "caught", games: 6, total: 20, fixed: false },
    { id: "laneCs", games: 7, total: 20, fixed: true },
  ],
  riskWindow: { from: 270, to: 390, deaths: 7, early: 16 },
  hotspot: { key: "river", n: 31, total: 94 },
  cause: { key: "caught", n: 14, total: 33 },
  // Só as partidas com a causa calculada: `total` ≤ `deaths`.
  tag: { key: "overextended", n: 19, total: 71 },
  // A regra ativa é a do hábito mais frequente (morrer cedo): o bloco a mostra no topo, com o hábito embaixo.
  rule: { rule: "earlyDeaths", games: 8, kept: 5 },
  lostPhase: { key: "mid", n: 6, total: 11 },
  champion: { id: 31, games: 7, wins: 4 },
};
/** Com poucas partidas (`&seuplano=poucas`): a regra do foco da última partida (sem hábito), a linha neutra e o campeão. */
export const mockHistoryPlanFew: HistoryPlan = {
  lane: null, games: 3, deaths: 14, habits: [], riskWindow: null, hotspot: null, cause: null, tag: null,
  rule: { rule: "beforeObjective", games: 0, kept: 0 }, lostPhase: null, champion: { id: 31, games: 2, wins: 1 },
};

export const mockSettings: Settings = {
  tier: "emerald_plus", region: "all", patch: "", autoImport: true, importRunes: true, importItems: true,
  importSpells: true, runeChoice: "pick", minGames: 200, replaceCurrentPage: false, flashSlot: 1, postGame: true,
  suggestBans: true, suggestPicks: true, matchupHistory: true, gamePlan: true, ownPlan: true, pickPool: "mastery", metric: "wpa", checkUpdates: true, layout: "phase",
  language: "", clientLocale: "pt_BR",
  // Desligada, como no Rust (`&parada=1|hora` liga).
  stopRule: { enabled: false, losses: 3, until: null },
  // Cópia do histórico: desligada, como no Rust.
  cloudBackup: false,
  backupDir: "",
  overlay: {
    enabled: true, inhibitors: true, nextItem: true, goldDiff: true, csPerMin: true, versus: true, versusTier: "", goldGraph: true, cards: true, offered: true, scout: true, opgg: false, spells: false, spellsCopy: true,
    skillOrder: true, objectives: true, waves: true, spawns: true, counterItems: true, opponent: true, stats: true, trinket: true,
    scoreboardKey: 9, csPos: null, itemPos: null, cardsPos: null, spellsPos: null, scoutPos: null, skillPos: null, objectivesPos: null, opponentPos: null, statsPos: null, trinketPos: null,
    goals: true, sound: true, volume: 30, goalPos: null, sizes: {},
    webs: [{ id: 1, name: "Spotify", url: "https://open.spotify.com/", hotkey: 119, hotkeyMods: 0, pinned: false, volume: 40, pos: null, width: 400, height: 260 }],
  },
};

/**
 * Quadro de exemplo do overlay em 1920×1080, combinando com um print real da partida aos 14:18
 * (85 de CS, 671 de ouro, 30 × 7): é o que sai nos prints do site. Posições de `hud.rs`.
 */
export const mockOverlay: OverlayFrame = {
  preview: true, edit: true, visible: true, tab: true, width: 1920, height: 1080, scale: 0.9, gameTime: 858,
  minimap: { x: 1654.5, y: 812.7, w: 254.7, h: 254.7 },
  scoreboard: { x: 380.4, y: 235.8, w: 1157.4, h: 465.3 },
  inhibitors: [{ x: 1853.4, y: 867.3, seconds: 154, ally: false }],
  // 671 de ouro não pagam a Égide: o lembrete sugere o componente mais caro que dá (Cristal de Rubi).
  nextItem: { id: 3068, cost: 400, part: 1028 },
  nextSkill: { key: "Q", order: ["Q", "E", "W"] },
  // 14:18: o Arauto nasce aos 15:00 e a próxima onda com canhão, a das 14:25 (a cada 2 ondas depois dos 14:00).
  objectives: [{ kind: "dragon", seconds: 48, soon: true }, { kind: "herald", seconds: 42, soon: true }, { kind: "baron", seconds: 215, soon: false }, { kind: "cannon", seconds: 7, soon: false }],
  // Três inimigos com roubo de vida: corte de cura que combina com o tanque.
  counters: [{ kind: "antiheal", item: 3076, cost: 800, ready: false, amount: 3 }],
  opponent: { alias: "Viego", cs: 12, level: 1, gold: -450 },
  stats: { kills: 4, deaths: 2, assists: 7, kda: 5.5, killShare: 0.61, visionPerMin: 1.1 },
  noTrinket: false,
  cs: { total: 85, perMin: 5.9 },
  versus: { tier: "platinum", lines: [
    { id: "cs", mine: 85, reference: 94.4, verdict: "even" }, { id: "takedowns", mine: 9, reference: 4.9, verdict: "good" }, { id: "deaths", mine: 2, reference: 1.7, verdict: "even" },
  ] },
  lanes: [1150, 400, 1800, 2350, 700].map((gold, i) => ({ x: 959.55, y: 349.2 + 75.6 * i, gold, allyAhead: i !== 2 })),
  graph: {
    rect: { x: 680.1, y: 710.1, w: 558, h: 135 },
    points: Array.from({ length: 86 }, (_, i) => {
      const t = Math.min(i * 10, 858);
      return [t, Math.round(2800 * (t / 858) ** 1.6 + 300 * Math.sin(t / 90))] as [number, number];
    }),
  },
  cards: null,
  // Só aparecem com ?feiticos=1 (desligado por padrão; os prints do site saem sem eles).
  spells: [
    { championId: 99, spell: 4, ready: 1130, seconds: 272, x: 981.6, y: 335.7 },
    { championId: 234, spell: 14, ready: 953, seconds: 95, x: 981.6, y: 513.9 },
  ].sort((a, b) => a.ready - b.ready),
  // Números inventados.
  scout: {
    enemies: [
      { championId: 122, hidden: false, loading: false, recent: 20, recentWins: 11, solo: { tier: "EMERALD", division: 2, lp: 40, wins: 61, losses: 0 }, flex: { tier: "PLATINUM", division: 4, lp: 12, wins: 20, losses: 0 }, streak: -4, games: 9, wins: 3, mastery: 152000, habit: "main", offRole: null, season: null },
      { championId: 64, hidden: false, loading: false, recent: 20, recentWins: 11, solo: { tier: "DIAMOND", division: 4, lp: 8, wins: 88, losses: 0 }, flex: null, streak: 3, games: 5, wins: 4, mastery: 88000, habit: null, offRole: null, season: null },
      { championId: 99, hidden: false, loading: false, recent: 20, recentWins: 11, solo: { tier: "GOLD", division: 1, lp: 71, wins: 30, losses: 0 }, flex: null, streak: 0, games: 1, wins: 0, mastery: 4000, habit: "new", offRole: "support", season: null },
      { championId: 222, hidden: false, loading: false, recent: 20, recentWins: 11, solo: { tier: "MASTER", division: 0, lp: 120, wins: 140, losses: 0 }, flex: { tier: "DIAMOND", division: 1, lp: 33, wins: 18, losses: 0 }, streak: 6, games: 11, wins: 8, mastery: 1240000, habit: "main", offRole: null, season: null },
      { championId: 412, hidden: true, loading: false, recent: 20, recentWins: 11, solo: null, flex: null, streak: 0, games: 0, wins: 0, mastery: null, habit: null, offRole: null, season: null },
    ],
    hiddenEnemies: 0,
    allies: [
      { championId: 86, hidden: false, loading: false, recent: 20, recentWins: 11, solo: { tier: "PLATINUM", division: 1, lp: 60, wins: 44, losses: 0 }, flex: null, streak: 2, games: 7, wins: 4, mastery: 310000, habit: null, offRole: null, season: null },
      { championId: 60, hidden: false, loading: false, recent: 20, recentWins: 11, solo: { tier: "EMERALD", division: 3, lp: 25, wins: 52, losses: 0 }, flex: null, streak: -3, games: 3, wins: 1, mastery: 46000, habit: null, offRole: null, season: null },
      { championId: 103, hidden: false, loading: false, recent: 20, recentWins: 11, solo: null, flex: { tier: "GOLD", division: 2, lp: 30, wins: 16, losses: 0 }, streak: 0, games: 2, wins: 1, mastery: 9000, habit: "new", offRole: null, season: null },
      { championId: 89, hidden: false, loading: false, recent: 20, recentWins: 11, solo: { tier: "DIAMOND", division: 4, lp: 2, wins: 71, losses: 0 }, flex: null, streak: 4, games: 8, wins: 6, mastery: 720000, habit: "main", offRole: null, season: null },
    ],
    hiddenAllies: 0,
  },
  loading: false,
  // Foco aos 14:18: a meta de visão (a de CS aos 10 já fechou, batida) e o aviso da conquista.
  goal: { metric: "visionMin", lowerBetter: false, target: 1.2, value: 1.08, until: null, pace: 1.14, state: "behind" },
  toast: { kind: "achievement", id: "cs10", medal: 1, value: 66 },
  settings: {
    enabled: true, inhibitors: true, nextItem: true, goldDiff: true, csPerMin: true, versus: true, versusTier: "", goldGraph: true, cards: true, offered: true, scout: true, opgg: false, spells: false, spellsCopy: true,
    skillOrder: true, objectives: true, waves: true, spawns: true, counterItems: true, opponent: true, stats: true, trinket: true,
    scoreboardKey: 9, csPos: null, itemPos: null, cardsPos: null, spellsPos: null, scoutPos: null, skillPos: null, objectivesPos: null, opponentPos: null, statsPos: null, trinketPos: null,
    goals: true, sound: true, volume: 30, goalPos: null, sizes: {}, webs: [],
  },
};

/** Tier list de exemplo (números inventados). */
export function mockTiers(lane: string | null): TierList {
  const ids = Object.keys(mockAssets.champions).map(Number);
  const shift = lane ? ["top", "jungle", "middle", "bottom", "support"].indexOf(lane) : 5;
  const entries = ids.map((_, i) => {
    const id = ids[(i * 5 + shift * 3) % ids.length];
    return {
      id, rank: i + 1, tier: Math.min(15, 1 + Math.floor((i * 15) / ids.length)), wr: 54.1 - i * 0.31 + ((i * 7) % 5) * 0.35,
      pr: 1.1 + ((i * 37) % 90) / 10, br: lane ? 0.4 + ((i * 53) % 140) / 10 : 0, games: 412000 - i * 17300 - ((i * 7919) % 9000),
      pctLane: lane ? 98 - ((i * 29) % 60) : 0, defaultLane: lane ?? "",
    };
  });
  return {
    lane: lane ?? "", aram: !lane, avgWr: 51.2, entries, warning: null,
    pageUrl: lane ? `https://lolalytics.com/lol/tierlist/?tier=emerald_plus&lane=${lane}` : "https://lolalytics.com/lol/tierlist/aram/?tier=all",
  };
}

/** O scout com a opção do OP.GG ligada: uma linha sem resposta. */
export const mockOpgg = (): OverlayFrame["scout"] => {
  const s = structuredClone(mockOverlay.scout);
  s?.enemies.forEach((e, i) => { if (!e.hidden && i !== 2) e.season = { solo: e.solo && [e.solo.wins, e.solo.wins - 6 + i * 4], champion: [40 + i * 13, 19 + i * 8] }; });
  s?.allies.forEach((e, i) => { e.season = { solo: e.solo && [e.solo.wins, e.solo.wins + 5 - i * 3], champion: [12 + i * 21, 7 + i * 10] }; });
  return s;
};

/** "kiwi:X" = ícone da pasta do Desordem; o resto vem da pasta da Arena. */
const augIcon = (file: string) =>
  `/lol-game-data/assets/ASSETS/UX/${file.startsWith("kiwi:") ? "Kiwi" : "Cherry"}/Augments/Icons/${file.replace("kiwi:", "")}_small.png`;
const aug = (name: string, file: string, rarity: Augment["rarity"], pickRate: number, tag: Augment["tag"]): Augment =>
  ({ name, icon: augIcon(file), rarity, pickRate, tag, off: false });

/** Cartas do ARAM: Desordem (nomes e ícones do jogo; popularidade e marcas inventadas). */
export const mockCards: Cards = {
  championId: 31, patch: "26.23", date: "2026-11-29",
  prismatic: [
    aug("Golias", "Goliath", "prismatic", 36, "strong"), aug("Manopla Adornada", "JeweledGauntlet", "prismatic", 60, "combo"),
    aug("Soco Místico", "MysticPunch", "prismatic", 32, "build"), aug("Arquimago", "Eureka", "prismatic", 39, "popular"),
    aug("Cientista Louco", "MadScientist", "prismatic", 36, "popular"), aug("Eureca", "Eureka", "prismatic", 45, "popular"),
  ],
  gold: [
    aug("Motor de Tanque", "Tank_Engine", "gold", 33, "combo"), aug("Engenho do Encolhimento", "kiwi:ShrinkEngine", "gold", 49, "build"),
    aug("Recursão", "Recursion", "gold", 54, "popular"), aug("ABELHAS!!!", "kiwi:Bees", "gold", 55, "popular"),
    aug("Sifão da Alma", "SoulSiphon", "gold", 30, "popular"), aug("Projétil Mágico", "MagicMissile", "gold", 22, "popular"),
  ],
  silver: [
    aug("ADAPte-se", "ADAPt", "silver", 38, "build"), aug("Força Bruta", "BluntForce", "silver", 48, "popular"),
    aug("Hemodrenagem", "GoreDrink", "silver", 34, "popular"), aug("Plano de Fuga", "kiwi:EscapePlan", "silver", 31, "popular"),
    aug("Fogo Duplo", "kiwi:TwinFire", "silver", 32, "popular"), aug("Zelote", "kiwi:Zealot", "silver", 27, "popular"),
  ],
  combos: [], avoid: [], byBuild: true, style: "ap",
};
mockCards.combos = [
  { cards: [mockCards.prismatic[0], mockCards.gold[0]], strong: true },
  { cards: [mockCards.prismatic[1], mockCards.gold[1], mockCards.silver[0]], strong: false },
];
mockCards.avoid = [aug("Shake Proteico", "kiwi:ProteinShake", "prismatic", 3, "popular")];

/** `set_vs`: o build contra o campeão escolhido (números inventados, amostra menor) ou o geral de volta. */
// O build do confronto vem sem núcleos (`builtBootSet3` vazio no lolalytics); o backend junta os do geral (`general`).
const generalBuild = { wr: mockSnapshot.build!.wr, n: mockSnapshot.build!.n, core: mockSnapshot.build!.core, coreFit: mockSnapshot.build!.coreFit };
export function mockVs(championId: number | null, lane: string | null) {
  // Um objeto novo a cada troca, como o que chega do backend (a janela guarda o build geral).
  const b = mockSnapshot.build!;
  mockSnapshot.vsChampionId = championId ?? 0;
  mockSnapshot.vsLane = championId ? lane : null;
  if (!championId) {
    mockSnapshot.build = { ...b, ...generalBuild, vs: null, general: null };
    return;
  }
  // Um pouco melhor ou pior conforme o id, para ver as duas cores.
  const delta = (championId % 9) - 5;
  mockSnapshot.build = { ...b, wr: generalBuild.wr + delta, n: 400 + (championId % 7) * 180, core: [], coreFit: [], vs: { championId, lane: lane ?? b.lane, usualWr: generalBuild.wr }, general: generalBuild };
}

/** `?modo=aram|mayhem`: deixa o snapshot e o overlay como numa sala desse modo (uma vez). */
let aramDone = false;
export async function mockAram(mode: "aram" | "mayhem") {
  if (aramDone) return;
  aramDone = true;
  // ARAM: um do banco acima do seu (Cho'Gath) e os outros abaixo, um deles por menos de 1 ponto.
  const ids = mode === "aram" ? [99, 31, 19, 254, 266, 412, 222] : [31, 99, 19, 254, 266, 412, 222];
  const wrs = [53.6, 52.3, 51.9, 50.8, 49.6, 48.7, 47.2];
  Object.assign(mockSnapshot, {
    mode, banning: false, canBan: false, bans: null, picks: null, synergy: null, enemyPicks: [], lane: null,
    allyPicks: [31, 99, 19, 254, 266],
    pageUrl: "https://lolalytics.com/lol/chogath/aram/build/?tier=all",
    cards: mode === "mayhem" ? { championId: 31, loading: false, cards: mockCards, note: null, choice: null } : null,
    bench: {
      loading: false, note: null, pageUrl: mode === "aram" ? "https://lolalytics.com/lol/tierlist/aram/?tier=all" : null,
      options: ids.map((championId, i) => ({
        championId, mine: championId === 31, wr: mode === "aram" ? wrs[i] : null, games: mode === "aram" ? 40000 - i * 4100 : 0,
        combos: mode === "mayhem" ? [4, 6, 2, 1, 1, 0, 0][i] : 0, strong: mode === "mayhem" && i < 2,
      })),
    },
  });
  Object.assign(mockSnapshot.build!, { aram: true, lane: "", lanes: [] });
  Object.assign(mockOverlay, { cards: mode === "mayhem" ? mockCards : null, inhibitors: [], cs: null, versus: null, lanes: [], objectives: [], opponent: null, noTrinket: false });
}

// Mensagens que no app vêm traduzidas pelo Rust: no navegador, dos mesmos arquivos do backend.
// No app (prévias do estúdio de temas) elas ficam fora do pacote.
const rustLocales: Record<string, () => Promise<Record<string, string>>> =
  import.meta.env.DEV ? import.meta.glob<Record<string, string>>("../../src-tauri/locales/*.json", { import: "default" }) : {};

/** `?lang=xx_YY`: janela e mensagens "do backend" nesse idioma (padrão: pt_BR). */
export async function mockLanguage(locale: string) {
  const { fileFor } = await import("./i18n/index.svelte");
  const load = rustLocales[`../../src-tauri/locales/${fileFor(locale)}.json`];
  const d = load ? await load() : {};
  const tr = (key: string, args: Record<string, string | number> = {}) =>
    Object.entries(args).reduce((s, [k, v]) => s.replace(`{${k}}`, String(v)), d[key] ?? key);
  const pct = (x: number) => tr("fmt.percent", { n: x.toFixed(1).replace(".", d["fmt.decimal"] ?? ".") });
  mockSnapshot.locale = locale;
  if (!load) {
    mockComposition.note = null;
    for (const it of mockComposition.items) it.slot = "";
    return;
  }
  mockSnapshot.import = {
    runes: { ok: true, msg: tr("runes.created") },
    items: { ok: true, msg: tr("items.saved_other", { count: 9 }) },
    spells: { ok: false, msg: tr("ban.notInSelect") },
  };
  for (const it of mockComposition.items) it.slot = tr("itemset.itemN", { n: Number(it.slot[0]) });
  mockComposition.note = tr("comp.armorItem", { item: mockAssets.items["3742"]?.name ?? "", wr: pct(55.6) });
}

export const mockUpdate: UpdateInfo = {
  version: "0.4.0", current: "0.3.1", notes: null,
  url: "https://github.com/nickmaglowsch/lobby-companion/releases/tag/v0.4.0",
};

/** "Página atual do cliente" que "Copiar do cliente" lê no navegador (runas da `mockAssets`). */
const mockClientPage = { name: "Cho AP", primaryStyle: 8100, subStyle: 8200, perks: [9923, 8139, 8140, 8135, 8226, 8234, 5005, 5008, 5001] };

// Com `?own=0` a janela começa sem páginas próprias (para ver os botões de criar).
const startEmpty = query.get("own") === "0";
let mockOwnPages: OwnPage[] = startEmpty ? [] : [
  { championId: 31, id: 1, name: "Tanque", primaryStyle: 8100, subStyle: 8200, perks: [9923, 8139, 8140, 8135, 8226, 8234, 5005, 5008, 5001],
    active: true, savedAt: 1795608000 },
  { championId: 31, id: 2, name: "Contra AD", primaryStyle: 8100, subStyle: 8400, perks: [9923, 8126, 8136, 8106, 8429, 8242, 5008, 5008, 5011],
    active: false, savedAt: 1795560000 },
];

/** Comandos das páginas próprias no navegador (mesma regra do backend, sem cliente). */
export function mockOwnCommand(cmd: string, args: Record<string, unknown>): OwnPage[] {
  const champ = (args.championId as number | undefined) ?? mockSnapshot.championId;
  const mine = () => mockOwnPages.filter((p) => p.championId === champ);
  const upsert = (pageId: number | null, name: string, page: { primaryStyle: number; subStyle: number; perks: number[] }) => {
    const existing = mine().find((p) => p.id === pageId);
    const id = existing?.id ?? Math.max(0, ...mine().map((p) => p.id)) + 1;
    // Mesma limpeza do `clean_name` (Rust): espaços, prefixo LC:, até 20 letras.
    const clean = name.trim().replace(/^LC:/, "").split(/\s+/).filter(Boolean).join(" ").slice(0, 20).trim();
    const entry: OwnPage = {
      championId: champ, id, name: clean || existing?.name || `Página ${mine().length + 1}`,
      primaryStyle: page.primaryStyle, subStyle: page.subStyle, perks: [...page.perks],
      active: true, savedAt: Math.floor(Date.now() / 1000),
    };
    mockOwnPages = [...mockOwnPages.filter((p) => !(p.championId === champ && p.id === id)), entry]
      .map((p) => (p.championId === champ ? { ...p, active: p.id === id } : p));
  };
  if (cmd === "save_own_runes") {
    upsert((args.pageId as number | null) ?? null, (args.name as string | null) ?? mockClientPage.name, mockClientPage);
  } else if (cmd === "save_own_runes_page") {
    upsert((args.pageId as number | null) ?? null, args.name as string, args as unknown as { primaryStyle: number; subStyle: number; perks: number[] });
  } else if (cmd === "delete_own_runes") {
    mockOwnPages = mockOwnPages.filter((p) => !(p.championId === champ && p.id === args.pageId));
  } else if (cmd === "choose_runes") {
    const choice = args.choice as string;
    const id = choice === "own" ? (args.pageId as number) : null;
    if (id !== null && !mine().some((p) => p.id === id)) throw "essa página não existe mais";
    mockOwnPages = mockOwnPages.map((p) => (p.championId === champ ? { ...p, active: p.id === id } : p));
    if (choice === "pick" || choice === "win") mockSettings.runeChoice = choice;
  }
  return structuredClone(mockOwnPages).sort((a, b) => a.championId - b.championId || a.id - b.id);
}

/** Os times numa partida (`&jogo=1`): nomes inventados, um perfil privado (sem nome) e um escondido pelo jogo. */
export const mockLineup: Lineup = {
  loading: false,
  allies: [
    { championId: 266, lane: "top", me: false, name: "Pedra Lunar#BR1", opgg: "https://op.gg/lol/summoners/br/Pedra%20Lunar-BR1" },
    { championId: 31, lane: "jungle", me: true, name: "Você Mesmo#BR1", opgg: "https://op.gg/lol/summoners/br/Voc%C3%AA%20Mesmo-BR1" },
    { championId: 99, lane: "middle", me: false, name: "Brisa do Norte#0001", opgg: "https://op.gg/lol/summoners/br/Brisa%20do%20Norte-0001" },
    { championId: 254, lane: "bottom", me: false, name: null, opgg: null },
    { championId: 19, lane: "support", me: false, name: "Chá Gelado#777", opgg: "https://op.gg/lol/summoners/br/Ch%C3%A1%20Gelado-777" },
  ],
  enemies: [
    { championId: 122, lane: "top", me: false, name: "Raio Laranja#BR1", opgg: "https://op.gg/lol/summoners/br/Raio%20Laranja-BR1" },
    { championId: 234, lane: "jungle", me: false, name: "Um Nome Bem Comprido Aqui#BR1", opgg: "https://op.gg/lol/summoners/br/Um%20Nome%20Bem%20Comprido%20Aqui-BR1" },
    { championId: 876, lane: "middle", me: false, name: "Folha Seca#2024", opgg: "https://op.gg/lol/summoners/br/Folha%20Seca-2024" },
    { championId: 62, lane: "bottom", me: false, name: "Maré Alta#BR1", opgg: "https://op.gg/lol/summoners/br/Mar%C3%A9%20Alta-BR1" },
  ],
  hiddenAllies: 0,
  hiddenEnemies: 1,
};

/** Temas no navegador: os do usuário ficam no `localStorage`; `?tema=<id>` escolhe um. */
export function mockThemes(cmd: string, args: Record<string, unknown>): unknown {
  const KEY = "lc-mock-themes";
  const read = (): Record<string, unknown> => {
    try { return JSON.parse(localStorage.getItem(KEY) ?? "{}"); } catch { return {}; }
  };
  const all = read();
  const id = args.id as string;
  if (cmd === "active_theme") {
    const chosen = query.get("tema") ?? (all["@active"] as string | undefined) ?? "hextec";
    return { id: chosen, theme: all[chosen] ?? null };
  }
  // Os oficiais ficam com a cópia embutida (`npm run dev` baixa da loja).
  if (cmd === "official_themes") return [];
  if (cmd === "list_themes") return Object.entries(all).filter(([k]) => k !== "@active").map(([file, theme]) => ({ file, theme }));
  if (cmd === "save_theme") all[id] = args.theme;
  else if (cmd === "delete_theme") delete all[id];
  else if (cmd === "choose_theme") all["@active"] = id;
  else return cmd === "save_download" ? `Downloads/${args.name}` : undefined;
  try { localStorage.setItem(KEY, JSON.stringify(all)); } catch { /* sem armazenamento */ }
}

/** Cópia do histórico nas configurações (`&copia=erro`: com o cliente fechado). */
export function mockBackupStatus(mode: string | null): BackupStatus {
  const now = Date.now();
  return mode === "erro"
    ? { cloudAt: 0, cloudError: "noClient", folderAt: now - 4 * 60_000, folderError: null, suggested: "C:/Users/voce/OneDrive" }
    : { cloudAt: now - 2 * 60_000, cloudError: null, folderAt: 0, folderError: null, suggested: "C:/Users/voce/OneDrive" };
}
