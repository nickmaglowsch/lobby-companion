// Temporadas da tela do elo e da evolução na inicial: os pontos de cada uma (elos lidos do cliente,
// o PdL de cada ranqueada e os registros do OP.GG), o eixo e os nomes.
import type { ClientSeason, Home, Ladder, Rank } from "$lib/types";
import { i18n, num, pts, t } from "$lib/i18n/index.svelte";
import { day, pointsShort, pointsTier, rankName, rankPoints, textWidth } from "./profile";

/** As duas filas ranqueadas, na ordem dos botões. */
export const LADDERS: Ladder[] = ["solo", "flex"];
export const QUEUES: Record<Ladder, number> = { solo: 420, flex: 440 };
const DAY = 86_400_000;
/** Mais que isto sem registro: o trecho do gráfico fica tracejado. */
export const GAP = 10 * DAY;

export type EloRank = { tier: string; division: number; lp: number };
export type EloPoint = {
  t: number;
  rank: EloRank;
  points: number;
  /** Ganho da partida (só nos pontos que vêm de uma ranqueada). */
  delta: number | null;
  champion: number | null;
  /** Lido do cliente (tem vitórias e derrotas) ou de uma ranqueada; sem isso, é um registro do OP.GG. */
  client: boolean;
};

export interface Season {
  key: string;
  /** Número do OP.GG (0 = não se sabe). */
  id: number;
  /** Fim da anterior e fim desta (null = não se sabe / ainda não acabou). */
  from: number | null;
  to: number | null;
  current: boolean;
  /** Só a temporada passada que o cliente conta (sem o OP.GG): fim e pico, sem datas. */
  client?: ClientSeason;
}

/** Temporadas do OP.GG pelo número, deduzidas das datas de fim de um perfil de verdade
 *  (2026-12-01): até 2022 uma por ano; 2023 em duas etapas, 2024 em três; 2025 e 2026 inteiras. */
const NAMES: Record<number, [number, number?]> = {
  6: [2016], 11: [2018], 13: [2019], 15: [2020], 17: [2021], 19: [2022], 21: [2023, 1], 23: [2023, 2],
  25: [2024, 1], 27: [2024, 2], 29: [2024, 3], 31: [2025], 33: [2026],
};

/** "2025", "2024 split 2"; sem o número do OP.GG, o ano pelas datas. */
export function seasonName(s: Season): string {
  const known = NAMES[s.id];
  if (known) return known[1] ? t("elo.split", { year: String(known[0]), n: known[1] }) : String(known[0]);
  if (s.client) return t("elo.last");
  // Uma temporada que acaba em janeiro é do ano anterior.
  const at = s.to ?? (s.from !== null ? s.from + 30 * DAY : Date.now());
  const d = new Date(at);
  return String(s.to !== null && d.getMonth() === 0 ? d.getFullYear() - 1 : d.getFullYear());
}

/** Da mais nova (a atual) para a mais velha. */
export function seasonList(home: Home): Season[] {
  const ends = [...(home.seasons ?? [])].sort((a, b) => a.end - b.end);
  const list: Season[] = ends.map((e, i) => ({ key: `s${e.id || e.end}`, id: e.id, from: i ? ends[i - 1].end : null, to: e.end, current: false }));
  // Sem o OP.GG, a passada que o cliente conta (fim e pico, sem datas).
  const last = home.season;
  if (!ends.length && last && (Object.keys(last.lastEnd ?? {}).length || Object.keys(last.lastPeak ?? {}).length)) {
    list.push({ key: "last", id: 0, from: null, to: null, current: false, client: last });
  }
  list.push({ key: "now", id: home.currentSeason ?? 0, from: ends.at(-1)?.end ?? null, to: null, current: true });
  return list.reverse();
}

/** Os pontos de uma fila numa temporada, na ordem do tempo. Elos iguais seguidos viram um ponto
 *  (fica o da partida, que tem o ganho). */
export function seasonPoints(home: Home, ladder: Ladder, s: Season): EloPoint[] {
  if (s.client) return [];
  const inside = (t: number) => (s.from === null || t > s.from) && (s.to === null || t <= s.to);
  const queue = QUEUES[ladder];
  const games = home.lpGames ?? [];
  const all: EloPoint[] = [
    ...(home.ranks[ladder] ?? []).map((p) => ({ t: p.t, rank: p.rank, points: p.points, delta: null, champion: null, client: p.rank.wins + p.rank.losses > 0 })),
    ...games.filter((g) => g.queue === queue && g.lp.tier).map((g) => ({ t: g.t, rank: g.lp, points: rankPoints(g.lp), delta: g.lp.delta, champion: g.champion, client: true })),
  ].filter((p) => inside(p.t)).sort((a, b) => a.t - b.t);
  const out: EloPoint[] = [];
  for (const p of all) {
    const last = out.at(-1);
    if (last && last.points === p.points && last.rank.tier === p.rank.tier) {
      if (p.delta !== null && last.delta === null) out[out.length - 1] = p;
    } else out.push(p);
  }
  return out;
}

/** O pico: o maior ponto, ou o pico que o cliente conta se for de uma divisão acima (o cliente não
 *  dá PdL nem data: `t` null e `lp` null). */
export function seasonPeak(points: EloPoint[], client: Rank | undefined): { rank: EloRank; lp: boolean; t: number | null } | null {
  const best = points.reduce<EloPoint | null>((a, p) => (!a || p.points > a.points ? p : a), null);
  const division = (r: EloRank) => rankPoints({ ...r, lp: 0 });
  if (client && (!best || division(client) > division(best.rank))) return { rank: { ...client, lp: 0 }, lp: false, t: null };
  return best && { rank: best.rank, lp: true, t: best.t };
}

/** Segmentos tracejados (o que vai do ponto anterior até `i`): muito tempo sem registro. */
export const gaps = (points: EloPoint[]) => points.map((p, i) => i > 0 && p.t - points[i - 1].t > GAP);

export const tierColor = (tier: string) => `var(--rank-${tier.toLowerCase()}, var(--rank-iron))`;

/** Eixo em divisões inteiras com folga dos dois lados; o nome curto na cor do elo (E2, P4…). */
export function rankAxis(values: number[], most = 4) {
  // A folga não passa do fundo da escada (Ferro IV, 0 PdL).
  const low = Math.max(0, Math.floor((Math.min(...values) - 15) / 100) * 100);
  const high = Math.ceil((Math.max(...values) + 15) / 100) * 100;
  const step = Math.max(100, Math.ceil((high - low) / (most * 100)) * 100);
  const ticks = [];
  for (let y = low; y <= high; y += step) ticks.push({ y, label: pointsShort(y), color: tierColor(pointsTier(y)) });
  return { low, high, ticks };
}

/** Um rótulo por mês no eixo do tempo (a cada 2 ou 3 com muitos meses); o ano aparece em janeiro e
 *  no primeiro. Nada muito perto das pontas, que o rótulo sairia do gráfico. */
export function monthTicks(from: number, to: number): { x: number; label: string }[] {
  const months = (to - from) / (30 * DAY);
  const every = months > 16 ? 3 : months > 8 ? 2 : 1;
  const d = new Date(from);
  d.setDate(1);
  d.setHours(0, 0, 0, 0);
  d.setMonth(d.getMonth() + 1);
  const out: { x: number; label: string }[] = [];
  const short = new Intl.DateTimeFormat(i18n.tag, { month: "short" });
  const long = new Intl.DateTimeFormat(i18n.tag, { month: "short", year: "numeric" });
  const edge = (to - from) * 0.04;
  for (let i = 0; d.getTime() < to - edge; d.setMonth(d.getMonth() + 1), i++) {
    if (i % every || d.getTime() < from + edge) continue;
    out.push({ x: d.getTime(), label: (out.length === 0 || d.getMonth() === 0 ? long : short).format(d) });
  }
  return out;
}

/** 0–1: onde o elo cai entre o Ferro IV e o Mestre (a barra da lista de temporadas). */
export const ladderShare = (points: number) => Math.min(1, Math.max(0.02, points / 2800));

/** Dica de um ponto da evolução: o campeão e o PdL da partida (se veio de uma), o elo, o dia e a fonte. */
export function rankTip(p: EloPoint, champName: (id: number) => string): string {
  const head = p.delta === null ? "" : `${p.champion ? champName(p.champion) + " " : ""}${t("home.lp", { n: pts(p.delta, 0) })} · `;
  return `${head}${rankName(p.rank)} · ${t("home.lp", { n: num(p.rank.lp) })} · ${day(p.t)}${p.client ? "" : " · OP.GG"}`;
}

/** Espaço dos nomes do eixo do elo: o do maior deles (antes, 62 px fixos empurravam o gráfico). */
export const axisLeft = (ticks: { label: string }[]) => Math.max(24, textWidth(ticks.map((x) => x.label), 10) + 10);
