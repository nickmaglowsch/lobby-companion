// Contas do overlay sem tela (`Overlay.svelte` desenha): onde e de que tamanho fica cada janelinha, o
// gráfico do ouro e os textos curtos do scout.
import { fixed, num } from "$lib/i18n/index.svelte";
import type { CustomWidget, Values } from "$lib/theme/schema";
import type { OverlaySettings, OverlayWidget, Rank, ScoutRow } from "$lib/types";

/** Janelinha que se arrasta: as de sempre, o gráfico e as próprias do tema ("custom:<id>"). */
export type Place = OverlayWidget | "graph" | `custom:${string}`;

// As cartas e o scout ficam à esquerda do placar (em 16:9 cabem sem encostar nele), o scout em cima.
// Suas estatísticas e o adversário da rota ficam à esquerda do CS; a próxima habilidade e o berloque,
// à esquerda do próximo item (perto da barra de habilidades); os objetivos, em cima do minimapa.
export const DEFAULT_POS: Record<OverlayWidget, [number, number]> = {
  cs: [0.885, 0.055], item: [0.6, 0.8], cards: [0.008, 0.28], spells: [0.885, 0.155], scout: [0.004, 0.06], goal: [0.885, 0.205],
  stats: [0.7, 0.055], opponent: [0.7, 0.095], skill: [0.33, 0.8], trinket: [0.45, 0.8], objectives: [0.86, 0.68],
};
/** Onde fica a posição salva de cada janelinha (`OverlaySettings`). */
export const SAVED = {
  cs: "csPos", item: "itemPos", cards: "cardsPos", spells: "spellsPos", scout: "scoutPos", goal: "goalPos",
  skill: "skillPos", objectives: "objectivesPos", opponent: "opponentPos", stats: "statsPos", trinket: "trinketPos",
} as const satisfies Record<OverlayWidget, string>;

/** Aparência das janelinhas no tema (`Theme.overlay`). */
export interface Look { widgets: Record<string, Values>; custom: CustomWidget[] }

/** Posição de uma janelinha: a arrastada nesta sessão, a salva, a do tema e, por fim, a de fábrica. */
export function widgetPos(p: Place, moved: Record<string, [number, number]>, settings: OverlaySettings | undefined, look: Look): [number, number] | null {
  const saved = p in SAVED ? settings?.[SAVED[p as OverlayWidget]] : null;
  const own = p.startsWith("custom:") ? look.custom.find((c) => `custom:${c.id}` === p)?.pos : (look.widgets[p]?.pos as [number, number] | null);
  return moved[p] ?? saved ?? own ?? (p in DEFAULT_POS ? DEFAULT_POS[p as OverlayWidget] : null);
}

/** Tamanho que o jogador deu à janelinha (multiplica o do tema). No estúdio (`preview`) vale o `scale` do tema. */
export function widgetSize(p: Place, sized: Record<string, number>, settings: OverlaySettings | undefined, preview: boolean): number {
  return sized[p] ?? (!preview && p in DEFAULT_POS ? settings?.sizes?.[p as OverlayWidget] : undefined) ?? 1;
}

/** Caminho do gráfico: x pelo tempo (0 → agora), y simétrico pelo maior valor. */
export function graphPaths(points: [number, number][], w: number, h: number) {
  const end = Math.max(60, points.at(-1)?.[0] ?? 60);
  const top = Math.max(1000, ...points.map(([, v]) => Math.abs(v)));
  const pad = 6;
  const X = (t: number) => (t / end) * w;
  const Y = (v: number) => h / 2 - (v / top) * (h / 2 - pad);
  const line = points.map(([t, v], i) => `${i ? "L" : "M"}${X(t).toFixed(1)},${Y(v).toFixed(1)}`).join(" ");
  const area = points.length ? `${line} L${X(points.at(-1)![0]).toFixed(1)},${h / 2} L${X(points[0][0]).toFixed(1)},${h / 2} Z` : "";
  return { line, area, top, mid: h / 2 };
}

/** Barras do gráfico (até 40, a última de cada trecho). */
export function bars(points: [number, number][], w: number, h: number) {
  const top = Math.max(1000, ...points.map(([, v]) => Math.abs(v)));
  const n = Math.min(40, points.length);
  const step = w / Math.max(1, n);
  return Array.from({ length: n }, (_, i) => {
    const v = points[Math.floor(((i + 1) * points.length) / n) - 1][1];
    const size = (Math.abs(v) / top) * (h / 2 - 6);
    return { x: i * step + step * 0.15, y: v >= 0 ? h / 2 - size : h / 2, w: step * 0.7, h: size, ally: v >= 0 };
  });
}

/** "E2", "M 120": sigla do elo com a divisão, ou com os PdL de Mestre para cima. */
const TIERS: Record<string, string> = { IRON: "I", BRONZE: "B", SILVER: "S", GOLD: "G", PLATINUM: "P", EMERALD: "E", DIAMOND: "D", MASTER: "M", GRANDMASTER: "GM", CHALLENGER: "C" };
export const rankName = (x: Rank) => `${TIERS[x.tier] ?? x.tier[0]}${x.division || ` ${num(x.lp)}`}`;
/** Porcentagem inteira de `wins` em `n`. */
export const whole = (wins: number, n: number) => `${Math.round((wins / n) * 100)}%`;
/** Número curto: "1.2M", "45k", "830". */
export const short = (n: number) => (n >= 1e6 ? `${fixed(n / 1e6, 1)}M` : n >= 1000 ? `${Math.round(n / 1000)}k` : num(n));
/** Cor do WR com o campeão, só com amostra. */
export const wrColor = (n: number, w: number, min: number) => (n < min ? "" : w * 100 >= n * 55 ? "good" : w * 100 <= n * 45 ? "bad" : "");
/** Vitórias e derrotas na solo: do OP.GG, senão do cliente, se ele der as derrotas. */
export const soloRecord = (x: ScoutRow, q: Rank): [number, number] | null => x.season?.solo ?? (q.losses > 0 ? [q.wins, q.losses] : null);
