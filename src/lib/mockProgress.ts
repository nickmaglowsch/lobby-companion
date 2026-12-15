// Progresso de exemplo para ver as telas no navegador (`npm run dev`, `?tela=progresso`). Números
// inventados; as partidas são as do `mockProfile.ts` (ids 1 a 14).
import type { Achievement, AchievementInfo, GameProgress, Goal, PersonalBest, Pillar, PillarStat, Progress } from "./types";

const DAY = 86_400_000;
const now = Date.now();

/** Série de 20 partidas que anda de `from` até `to`, com um vaivém para parecer de verdade. */
const walk = (from: number, to: number, wiggle: number, digits = 2) =>
  Array.from({ length: 20 }, (_, i) => {
    const v = from + ((to - from) * i) / 19 + wiggle * Math.sin(i * 1.9 + from);
    return Number(v.toFixed(digits));
  });

/** Passo da meta de cada medida (`Metric::step` no `progress.rs`). */
const STEP: Record<string, number> = {
  csMin: 0.3, csDiff10: 4, visionMin: 0.1, mapControl: 1, epicShare: 0.05, kp14: 0.05, goldMid: 200, deathsLate: 1, laneTakedowns15: 1, caught: 1,
};
const pillar = (id: Pillar, metric: string, now_: number | null, before: number | null, reference: number | null, series: number[], lowerBetter = false): PillarStat =>
  ({ id, metric, lowerBetter, now: now_, before, reference, series, step: STEP[metric] ?? 1 });

// Os pilares do caçador (a rota do exemplo): sem a fase de rotas (`Pillar::fits`).
const pillars: PillarStat[] = [
  pillar("farm", "csMin", 6.9, 6.2, 7.4, walk(6.1, 7.1, 0.5, 1)),
  pillar("vision", "visionMin", 1.05, 0.92, 1.31, walk(0.85, 1.1, 0.15)),
  // Detectoras compradas + sentinelas destruídas por partida.
  pillar("control", "mapControl", 4.2, 3.1, null, walk(2.8, 4.4, 0.9, 1)),
  pillar("objectives", "epicShare", 0.54, 0.47, null, walk(0.42, 0.58, 0.08)),
  pillar("early", "kp14", 0.51, 0.49, 0.55, walk(0.46, 0.53, 0.07)),
  pillar("mid", "goldMid", -120, -380, null, walk(-450, 0, 300, 0)),
  pillar("late", "deathsLate", 1.4, 1.9, 1.2, walk(2.1, 1.3, 0.4, 1), true),
  pillar("ganks", "laneTakedowns15", 2.6, 2.1, 2.9, walk(1.8, 2.8, 0.6, 1)),
  pillar("map", "caught", 1.6, 1.5, null, walk(1.4, 1.7, 0.4, 1), true),
];

const focus: Goal[] = [
  {
    pillar: "farm", metric: "cs10", lowerBetter: false, target: 62, start: 55, step: 2, suggested: false, lane: "jungle",
    tries: [58, 63, 61, 60, 66].map((value, i) => ({ game: 5 - i, value, hit: value >= 62 })),
  },
  {
    pillar: "vision", metric: "visionMin", lowerBetter: false, target: 1.2, start: 1.0, step: 1, suggested: true, lane: "jungle",
    tries: [1.0, 1.31, 1.25].map((value, i) => ({ game: 3 - i, value, hit: value >= 1.2 })),
  },
];

/** Conquistas: o catálogo inteiro, com onde você está em cada uma. */
const ach = (id: string, p: Pillar | null, steps: [number, number, number], value: number, live: boolean, days: number | null = null, game: number | null = null): Achievement => {
  const medal = (steps.filter((s) => value >= s).length) as Achievement["medal"];
  return { id, pillar: p, steps, value, live, medal, unlocked: medal && days !== null ? now - days * DAY : null, game: medal ? game : null };
};
const achievements: Achievement[] = [
  ach("cs10", "farm", [60, 70, 80], 66, true, 0.1, 1),
  ach("csMin", "farm", [7, 8, 9], 8.4, false, 3, 6),
  ach("cleanLane", "lane", [1, 5, 15], 7, true, 0.1, 1),
  ach("csLead", "lane", [10, 20, 30], 14, false, 5, 9),
  ach("visionMin", "vision", [1.5, 2, 2.5], 1.31, false),
  ach("control", "control", [2, 3, 4], 1, false),
  ach("sweeper", "control", [5, 10, 15], 6, false, 8, 12),
  ach("epic", "objectives", [10, 50, 150], 38, false, 4, 7),
  ach("dragons", "objectives", [2, 3, 4], 1, false),
  ach("firstBlood", "early", [1, 5, 15], 4, true, 6, 10),
  ach("earlyKp", "early", [0.6, 0.7, 0.8], 0.82, false, 2, 4),
  ach("comeback", "mid", [2000, 4000, 6000], 1300, false),
  ach("cleanLate", "late", [1, 5, 15], 3, false, 1, 3),
  ach("gankKills", "ganks", [2, 3, 4], 3, false, 0.1, 1),
  ach("noCaught", "map", [3, 10, 30], 9, false, 2, 4),
  ach("perfect", null, [1, 3, 10], 0, false),
  ach("multi", null, [2, 3, 4], 3, true, 3, 6),
  ach("streak", null, [3, 5, 10], 4, false, 0.1, 1),
];

const records: PersonalBest[] = [
  { id: "cs10", champion: 31, value: 71, game: 6, t: now - 3 * DAY, before: 66 },
  { id: "csMin", champion: 31, value: 8.4, game: 6, t: now - 3 * DAY, before: 7.9 },
  { id: "visionMin", champion: 254, value: 1.9, game: 2, t: now - 1 * DAY, before: 1.6 },
  { id: "kp", champion: 64, value: 0.82, game: 4, t: now - 2 * DAY, before: 0.77 },
  { id: "goldDiff15", champion: 31, value: 1850, game: 1, t: now - 0.1 * DAY, before: 1420 },
];

export const mockProgress: Progress = {
  focus,
  pillars,
  achievements,
  records,
  weeks: [[2, 6], [3, 8], [4, 7], [3, 5], [5, 8], [6, 9], [7, 10], [4, 5]].map(([hit, tried], i) => ({ from: now - (7 - i) * 7 * DAY, hit, tried })),
  streak: 3,
  bestStreak: 5,
  games: 40,
  suggested: "vision",
  lane: "jungle",
};

/** O catálogo das conquistas: o baixado do repositório delas (`npm run dev` baixa); sem ele, pelo id. */
const official = import.meta.glob<{ achievements: AchievementInfo[] }>("/src-tauri/official/achievements.json", { eager: true, import: "default" });
export function mockAchievementCatalog(): AchievementInfo[] {
  const got = Object.values(official)[0]?.achievements;
  if (got?.length) return got.map(({ id, format, text }) => ({ id, format, text }));
  return achievements.map((a) => ({ id: a.id, format: "int", text: { en: { name: a.id, desc: "{n}" } } }));
}

/** O que cada partida trouxe: a mais nova (id 1) com conquista, recorde e as duas metas. */
export function mockGameProgress(id: number): GameProgress {
  const fresh = id === 1;
  return {
    goals: [
      { pillar: "farm", metric: "cs10", lowerBetter: false, target: 62, value: fresh ? 66 : 58, hit: fresh, raised: fresh },
      { pillar: "vision", metric: "visionMin", lowerBetter: false, target: 1.2, value: 1.25, hit: true, raised: false },
    ],
    unlocked: fresh ? [{ id: "cs10", medal: 1 }, { id: "cleanLane", medal: 2 }, { id: "gankKills", medal: 2 }] : [],
    records: fresh ? [records[4]] : [],
    pillars: pillars.map((p) => ({ id: p.id, metric: p.metric, lowerBetter: p.lowerBetter, value: p.series.at(-1)!, median: p.now!, step: p.step })),
    streak: fresh ? 3 : 0,
  };
}

export function mockSetFocus(list: Pillar[]): Progress {
  const keep = mockProgress.focus.filter((g) => list.includes(g.pillar));
  const add = list.filter((p) => !keep.some((g) => g.pillar === p)).map((p): Goal => {
    const s = pillars.find((x) => x.id === p)!;
    const start = s.now ?? 0;
    const target = Number((s.lowerBetter ? start * 0.85 : start > 0 ? start * 1.1 : start + 3).toFixed(2));
    return { pillar: p, metric: s.metric, lowerBetter: s.lowerBetter, target, start, step: 1, tries: [], suggested: false, lane: "jungle" };
  });
  mockProgress.focus = [...keep, ...add].slice(0, 2);
  return { ...mockProgress };
}
