// Causa de cada morte (etiquetas de `ReviewDeath.tags`), o foco da partida (`Review.focus`), a regra que você
// levou para ela (`Review.rule`) e a fase em que ela foi perdida (`Review.lostPhase`): que etiquetas mostrar, o
// texto de cada uma e o "porquê" do foco, sem estado (`Match.svelte`, `DeathTags.svelte`, `DraftInsights.svelte`).
import type { DeathTag, GamePhase, Review, ReviewDeath, ReviewRule, ReviewTip } from "$lib/types";
import { num, t } from "$lib/i18n/index.svelte";
import { tipText } from "./profile";

/** As etiquetas na ordem do enum do Rust (`review::DeathTag`): é a ordem em que aparecem. */
export const DEATH_TAGS: DeathTag[] = ["behind", "beforeObjective", "revenge", "firstInFight", "overextended", "greedy"];
/** Todo id de ponto a melhorar que o `review.rs` pode mandar (métricas e momentos): cada um tem regra. */
export const TIP_RULES = [
  "cs", "damage", "deaths", "kp", "vision",
  "earlyDeaths", "objectiveDeaths", "caught", "costlyDeath", "thrown", "farmDrop", "controlWards", "laneGold", "laneCs",
];
/** Regras com texto (`review.rule.<id>`): a de cada ponto e a de cada etiqueta. */
export const RULES: string[] = [...TIP_RULES, ...DEATH_TAGS];

export const isTag = (x: string): x is DeathTag => (DEATH_TAGS as string[]).includes(x);

/** Etiquetas de uma morte para mostrar: só as conhecidas, sem repetir, na ordem do enum. */
export function deathTags(d: Pick<ReviewDeath, "tags">): DeathTag[] {
  const has = new Set(d.tags ?? []);
  return DEATH_TAGS.filter((x) => has.has(x));
}

/** Texto curto da pílula; a de ouro parado mostra o ouro, quando se sabe ("1,450 gold in pocket"). */
export function tagLabel(tag: DeathTag, gold: number | null): string {
  return tag === "greedy" && gold !== null ? t("review.tagGold", { gold: num(Math.round(gold)) }) : t(`review.tag.${tag}`);
}
export const tagHint = (tag: DeathTag) => t(`review.tagHint.${tag}`);
export const ruleText = (rule: string) => t(`review.rule.${rule}`);

/** O foco pronto para a tela: a regra, o porquê (se a regra é de uma causa, em quantas das mortes do ponto ela
 *  aparece, e o título do ponto) e o ponto, cujo custo vai na coluna da direita. Null sem foco ou com uma regra que a
 *  janela não conhece (backend mais novo). */
export interface FocusView {
  rule: string;
  /** Partes da linha do porquê, na ordem: causa ("x em n de m mortes") e título do ponto. */
  why: string[];
  /** O ponto do foco (com `gold`/`chance`); null se ele não veio na lista. */
  tip: ReviewTip | null;
}
export function focusView(r: Review): FocusView | null {
  const f = r.focus;
  if (!f || !RULES.includes(f.rule)) return null;
  const tip = r.tips.find((x) => x.id === f.tip) ?? null;
  const why: string[] = [];
  // A causa primeiro: é ela que explica a regra; o título do ponto (longo) vem depois e é o que se corta.
  if (isTag(f.rule)) {
    // As mortes do ponto (os momentos dele); sem momentos (a métrica de mortes), todas.
    const list = f.times.length ? r.deaths.filter((d) => f.times.includes(d.t)) : r.deaths;
    const n = list.filter((d) => d.tags?.includes(f.rule as DeathTag)).length;
    if (n) why.push(t("review.focusTag", { tag: t(`review.tag.${f.rule}`), n, total: list.length }));
  }
  if (tip) why.push(tipText(r, tip, false)[0]);
  return { rule: f.rule, why, tip };
}

/** A regra desta partida (a que o app mostrou antes dela) e se foi cumprida; null sem regra, fora do Rift ou com
 *  uma regra que a janela não conhece (backend mais novo). */
export function ruleOfGame(r: Review): ReviewRule | null {
  const x = r.rule;
  return r.rift && x && RULES.includes(x.rule) ? x : null;
}

/** "Cumprida em 3 das 5…" pela chave dada (`review.ruleRecord`, `ownPlan.ruleRecord`); null sem partidas contadas
 *  ou com um número que não fecha (mais cumpridas que partidas). */
export function ruleRecord(key: string, games: number, kept: number): string | null {
  return games > 0 && kept >= 0 && kept <= games ? t(key, { kept, games }) : null;
}

/** Nome da fase como na economia do resumo (rotas 0–14, meio 14–25, fim 25+): `perf.phase.*`. */
export const phaseName = (p: GamePhase) => t(`perf.phase.${p === "early" ? "lane" : p}`);

/** "Meio de jogo: o ouro do time caiu 6.800" (só derrota no Rift); sem queda de ouro (perdeu à frente), a fase em
 *  que a chance de vitória mais caiu. Null sem o dado. */
export function lostPhaseText(r: Review): string | null {
  const x = r.lostPhase;
  if (!x || r.win || !r.rift) return null;
  const phase = phaseName(x.phase);
  return x.gold < 0 ? t("review.lostGold", { phase, gold: num(Math.round(-x.gold)) }) : t("review.lostChance", { phase });
}

/** A regra ativa para a próxima partida (`Home.rule`, a mesma da seleção); null sem regra ou com uma que a janela
 *  não conhece (backend mais novo). */
export function nextRule(x: { rule: string; games: number; kept: number } | null | undefined) {
  return x && RULES.includes(x.rule) ? x : null;
}

/** A regra desta partida (`Snapshot.liveRule`, `LiveToast.id` do aviso `rule`), se a janela a conhece. */
export const knownRule = (rule: string | null | undefined): string | null => (rule && RULES.includes(rule) ? rule : null);
