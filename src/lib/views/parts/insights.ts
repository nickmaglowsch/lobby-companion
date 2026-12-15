// Contas do plano de jogo, do "Seu plano" e do histórico no confronto (`DraftInsights.svelte`, `app.refreshInsights`), sem estado.
import type { DeathKind, DeathTag, GameMode, GamePhase, GamePlan, HistoryPlan, MatchupRecord, PlanHabit, Settings } from "$lib/types";
import { RULES } from "./focus";

export const PHASES: GamePhase[] = ["early", "mid", "late"];

/** O que pedir na seleção. `key` muda quando muda algo que pede outra conta. Só na seleção do Rift (o
 *  backend confere de novo): o plano com algum aliado e inimigo, o histórico com algum inimigo. O "Seu plano"
 *  (`own`) é só das suas partidas: vale desde o começo da seleção, sem esperar inimigo, e muda com a sua
 *  posição (`lane`) e o seu campeão. */
export function insightRequest(o: {
  inChampSelect: boolean;
  mode: GameMode;
  allies: number[];
  enemies: number[];
  championId: number | null | undefined;
  /** A sua posição na seleção (`LANES`); null = sem posição (normal às cegas, personalizada). */
  lane?: string | null;
  settings: Pick<Settings, "gamePlan" | "matchupHistory" | "ownPlan" | "tier" | "region" | "patch"> | null;
}): { key: string; plan: boolean; matchups: boolean; own: boolean } {
  const st = o.settings;
  const rift = o.inChampSelect && o.mode === "rift" && !!st;
  const on = rift && o.enemies.length > 0;
  const own = rift && !!st?.ownPlan;
  const key = JSON.stringify([
    on, own, o.allies, o.enemies, o.championId ?? null, own ? (o.lane ?? null) : null,
    st?.gamePlan, st?.matchupHistory, st?.tier, st?.region, st?.patch,
  ]);
  return { key, plan: on && !!st?.gamePlan && o.allies.length > 0, matchups: on && !!st?.matchupHistory, own };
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

/** Partidas do Rift (com as mortes guardadas) que o "Seu plano" precisa para dizer algo (o mesmo corte que o
 *  backend usa para ficar só com a rota, `history.rs`). Abaixo disso, só a linha neutra. */
export const OWN_PLAN_MIN = 5;
/** Hábitos que têm regra (`ownPlan.rule.<id>`); outro id que o backend mande fica de fora. */
export const PLAN_RULES = ["earlyDeaths", "caught", "laneGold", "laneCs"];

/** A regra ativa do "Seu plano" (a mesma da inicial e do overlay: `history::active_rule`), em destaque no topo: o
 *  texto é `review.rule.<rule>`; `games`/`kept`: das partidas em que ela valia, em quantas foi cumprida. `habit`: o
 *  hábito atual de onde ela veio (a linha "em N das suas M partidas" vai embaixo dela, e a regra do hábito sai da
 *  lista para não repetir). Null sem regra ou com uma que a janela não conhece. Vale mesmo com poucas partidas (pode
 *  ser o foco da última). */
export interface ActiveRule { rule: string; games: number; kept: number; habit: PlanHabit | null }
export function activeRule(p: HistoryPlan): ActiveRule | null {
  const x = p.rule;
  if (!x || !RULES.includes(x.rule)) return null;
  const habit = p.habits.find((h) => !h.fixed && h.id === x.rule && PLAN_RULES.includes(h.id)) ?? null;
  return { rule: x.rule, games: x.games, kept: x.kept, habit };
}

/** Uma linha do "Seu plano": regra de um hábito atual, hábito corrigido, janela de risco, zona, causa (etiqueta),
 *  fase em que o ouro mais cai nas derrotas ou tipo de morte. */
export type OwnPlanLine =
  | { kind: "rule"; habit: PlanHabit }
  | { kind: "fixed"; habit: PlanHabit }
  | { kind: "risk"; from: number; to: number; deaths: number; early: number }
  | { kind: "hotspot"; key: string; n: number; total: number }
  | { kind: "tag"; key: DeathTag; n: number; total: number }
  | { kind: "lost"; key: GamePhase; n: number; total: number }
  | { kind: "cause"; key: DeathKind; n: number; total: number };

/** O que mostrar do "Seu plano" embaixo da regra ativa (`activeRule`), na ordem: as regras dos hábitos atuais (até
 *  2 contando a ativa; compacto, nenhuma além dela, ou 1 sem ela), os corrigidos, a janela de risco, a zona, a causa
 *  mais comum (etiqueta) e o tipo de morte, até 3 desses números das mortes, e depois a fase em que o ouro mais cai
 *  nas derrotas (não é das mortes: não disputa o lugar delas). A causa vem antes do tipo: diz o porquê, e o tipo é o
 *  que sai quando sobram os quatro. Compacto: uma regra (ou, sem nenhuma, um corrigido) e só o primeiro dos
 *  números (a fase só sem nenhum). Com menos de `OWN_PLAN_MIN` partidas, nada (a janela mostra a linha neutra). */
export function ownPlanLines(p: HistoryPlan, compact: boolean): OwnPlanLine[] {
  if (p.games < OWN_PLAN_MIN) return [];
  const active = activeRule(p);
  const known = p.habits.filter((h) => PLAN_RULES.includes(h.id));
  const rules = known
    .filter((h) => !h.fixed && h !== active?.habit)
    .slice(0, (compact ? 1 : 2) - (active ? 1 : 0))
    .map((habit): OwnPlanLine => ({ kind: "rule", habit }));
  const fixed = known.filter((h) => h.fixed).slice(0, compact ? (rules.length || active ? 0 : 1) : 2).map((habit): OwnPlanLine => ({ kind: "fixed", habit }));
  const facts: OwnPlanLine[] = [];
  if (p.riskWindow) facts.push({ kind: "risk", ...p.riskWindow });
  if (p.hotspot) facts.push({ kind: "hotspot", ...p.hotspot });
  if (p.tag) facts.push({ kind: "tag", ...p.tag });
  if (p.cause) facts.push({ kind: "cause", ...p.cause });
  const shown = facts.slice(0, compact ? 1 : 3);
  if (p.lostPhase && !(compact && shown.length)) shown.push({ kind: "lost", ...p.lostPhase });
  return [...rules, ...fixed, ...shown];
}
