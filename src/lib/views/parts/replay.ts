// Linha do tempo da análise (`Match.svelte`, aba `timeline`): os momentos para rever no replay (`Review.replay`), o
// que aconteceu sem você (`Review.missed`) e as marcas do gráfico, sem estado.
import type { Objective, Review, ReviewMissed, ReviewMoment, ReviewSwing } from "$lib/types";
import { num, pct, t } from "$lib/i18n/index.svelte";
import { at, objectiveName } from "./profile";

/** Tipos de momento que a janela sabe escrever (`review.moment.<kind>`), na ordem do backend. */
export const MOMENTS: ReviewMoment["kind"][] = ["firstDeath", "firstObjectiveLost", "costliestFight"];
/** Monstros épicos (`kind.epic()` do Rust): torre e inibidor não são "objetivo sem você". */
const EPIC: Objective[] = ["dragon", "elder", "baron", "herald", "grubs", "atakhan"];
/** Distância (ms) para dizer que dois tempos são o mesmo evento (o objetivo da marca e o do momento). */
const SAME = 5000;

/** Um momento pronto: o tempo, o texto e um detalhe (o objetivo, a chance antes → depois da luta). */
export interface MomentView { t: number; kind: ReviewMoment["kind"]; text: string; detail: string }

/** A virada que contém `ms` (a luta de um momento), se houver. */
export const swingAt = (swings: ReviewSwing[], ms: number) => swings.find((s) => s.from - SAME <= ms && ms <= s.to + SAME) ?? null;

/** O objetivo do inimigo no tempo `ms` (pelas marcas do gráfico). */
const enemyObjective = (r: Review, ms: number) => r.marks.find((m) => !m.ally && EPIC.includes(m.kind) && Math.abs(m.t - ms) <= SAME)?.kind ?? null;

/** Os momentos do replay em ordem de tempo, só os tipos conhecidos e sem repetir o tempo. Só no Rift. */
export function replayView(r: Review): MomentView[] {
  if (!r.rift) return [];
  const seen = new Set<number>();
  return (r.replay ?? [])
    .filter((m) => MOMENTS.includes(m.kind) && !seen.has(m.t) && seen.add(m.t))
    .sort((a, b) => a.t - b.t)
    .map((m) => {
      let detail = "";
      if (m.kind === "firstObjectiveLost") {
        const o = enemyObjective(r, m.t);
        if (o) detail = objectiveName(o);
      } else if (m.kind === "costliestFight") {
        const s = swingAt(r.swings, m.t);
        if (s) detail = `${pct(s.before * 100)} → ${pct(s.after * 100)}`;
      }
      return { t: m.t, kind: m.kind, text: t(`review.moment.${m.kind}`), detail };
    });
}

/** Algo sem você, pronto: "Objetivo sem você: Dragão" e onde você estava ("você estava morto", "a 6.200 unidades"). */
export interface MissedView { t: number; kind: ReviewMissed["kind"]; text: string; where: string }

/** Distância arredondada para 100 unidades (a posição vem de um ponto por minuto). */
const far = (d: number) => num(Math.round(d / 100) * 100);

export function missedView(r: Review): MissedView[] {
  if (!r.rift) return [];
  return (r.missed ?? [])
    .filter((x) => x.kind === "fight" || (x.kind === "objective" && x.objective))
    .sort((a, b) => a.t - b.t)
    .map((x) => ({
      t: x.t,
      kind: x.kind,
      // Embaixo do título "Sem você": o objetivo só pelo nome, para caber na coluna estreita.
      text: x.kind === "objective" ? objectiveName(x.objective!) : t("review.missedFight"),
      where: x.dead ? t("review.missedDead") : t("review.missedFar", { n: far(x.distance) }),
    }));
}

/** Marca do gráfico (`LineChart`): `good` = do seu time (em cima), false = do inimigo (embaixo), null = sem você. */
export interface ChartMark { x: number; label: string; good: boolean | null }

/** As marcas do gráfico: os objetivos (seu time em cima, o inimigo embaixo) e as lutas sem você (em cima, neutras).
 *  O objetivo que o inimigo pegou sem você não ganha outra marca: a dele diz isso (sem a dele, ganha uma). */
export function timelineMarks(r: Review): ChartMark[] {
  const missed = missedView(r);
  const objectives = r.marks.map((m): ChartMark => {
    const label = `${at(m.t)} ${objectiveName(m.kind)} · ${t(m.ally ? "review.ally" : "review.enemy")}`;
    const lost = m.ally ? undefined : missed.find((x) => x.kind === "objective" && Math.abs(x.t - m.t) <= SAME);
    return { x: m.t, good: m.ally, label: lost ? `${label} · ${lost.where}` : label };
  });
  const alone = missed
    .filter((x) => x.kind === "fight" || !r.marks.some((m) => !m.ally && Math.abs(x.t - m.t) <= SAME))
    .map((x): ChartMark => ({ x: x.t, good: x.kind === "fight" ? null : false, label: `${at(x.t)} ${x.text} · ${x.where}` }));
  return [...objectives, ...alone];
}
