// Contas do plano de jogo e do histórico no confronto (`DraftInsights.svelte`, `app.refreshInsights`), sem estado.
import type { GameMode, GamePhase, GamePlan, MatchupRecord, Settings } from "$lib/api";

export const PHASES: GamePhase[] = ["early", "mid", "late"];

/** O que pedir na seleção. `key` muda quando muda algo que pede outra conta. Só na seleção do Rift (o
 *  backend confere de novo): o plano com algum aliado e inimigo, o histórico com algum inimigo. */
export function insightRequest(o: {
  inChampSelect: boolean;
  mode: GameMode;
  allies: number[];
  enemies: number[];
  championId: number | null | undefined;
  settings: Pick<Settings, "gamePlan" | "matchupHistory" | "tier" | "region" | "patch"> | null;
}): { key: string; plan: boolean; matchups: boolean } {
  const st = o.settings;
  const on = o.inChampSelect && o.mode === "rift" && !!st && o.enemies.length > 0;
  const key = JSON.stringify([on, o.allies, o.enemies, o.championId ?? null, st?.gamePlan, st?.matchupHistory, st?.tier, st?.region, st?.patch]);
  return { key, plan: on && !!st?.gamePlan && o.allies.length > 0, matchups: on && !!st?.matchupHistory };
}

/** Seu time menos o inimigo na fase `i` (pontos de WR); null sem dado dos dois. */
export function phaseDiff(p: GamePlan | null, i: number): number | null {
  const a = p?.allies[i];
  const e = p?.enemies[i];
  return a == null || e == null ? null : a - e;
}

/** Escala das barras: a maior diferença, no mínimo 2 pontos (diferenças pequenas não enchem a barra). */
export function phaseScale(p: GamePlan | null): number {
  return Math.max(2, ...PHASES.map((_, i) => Math.abs(phaseDiff(p, i) ?? 0)));
}

/** Chave do texto do plano: com poucos campeões, "preliminar"; senão a melhor fase do seu time, senão a
 *  pior, senão "parelho". */
export function verdictKey(p: GamePlan): string {
  if (p.preliminary) return "plan.preliminary";
  return p.best ? `plan.best.${p.best}` : p.worst ? `plan.worst.${p.worst}` : "plan.even";
}

/** Cor de um número já dividido pela sua unidade de "faz diferença" (1 = um ponto de WR, 5 CS, 300 de ouro). */
export function tone(x: number | null): "up" | "down" | "" {
  return x === null ? "" : x >= 1 ? "up" : x <= -1 ? "down" : "";
}

/** Cor do retrospecto: mais vitórias que derrotas, menos, ou empate. */
export function recordTone(m: Pick<MatchupRecord, "wins" | "games">): "up" | "down" | "" {
  return m.wins * 2 > m.games ? "up" : m.wins * 2 < m.games ? "down" : "";
}
