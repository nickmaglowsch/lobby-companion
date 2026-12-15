// Regra de parada da sessão (`Settings.stopRule`): o jogador decide antes de jogar quando parar, e a inicial só
// lembra quando ela foi atingida. Nunca bloqueia, fecha ou impede a fila: é só uma linha na tela. A conta é aqui
// (a sessão já é calculada na janela, `session` de `profile.ts`); o Rust só guarda a opção.
import type { MatchLine, Settings } from "$lib/types";
import { i18n, t } from "$lib/i18n/index.svelte";
import type { Session } from "./profile";

export type StopRule = Settings["stopRule"];
/** Derrotas que se aceitam na regra (as mesmas que o Rust valida ao ler). */
export const STOP_LOSSES_MIN = 1;
export const STOP_LOSSES_MAX = 10;
/** Hora em que o "dia de jogo" vira: "parar depois das 23:00" vale também à 1:00 da madrugada seguinte, e uma
 *  sessão que começa às 10:00 não está "depois das 23:00" da véspera. */
export const DAY_START = 6;

/** Por que a regra foi atingida: as derrotas da sessão ou o horário. */
export type StopHit = { kind: "losses"; n: number } | { kind: "until"; at: string };

/** Número de derrotas válido (inteiro de 1 a 10) ou null. */
export function stopLosses(x: number | null | undefined): number | null {
  return typeof x === "number" && Number.isInteger(x) && x >= STOP_LOSSES_MIN && x <= STOP_LOSSES_MAX ? x : null;
}

/** "HH:MM" válido (00:00 a 23:59) em minutos desde a meia-noite, ou null. */
export function stopMinutes(x: string | null | undefined): number | null {
  const m = /^([01]\d|2[0-3]):([0-5]\d)$/.exec(x ?? "");
  return m ? Number(m[1]) * 60 + Number(m[2]) : null;
}

/** Minutos desde o começo do dia de jogo (`DAY_START`). */
const sinceDayStart = (minutes: number) => (minutes - DAY_START * 60 + 1440) % 1440;

/** A regra foi atingida? Só com ela ligada e uma sessão agora: as derrotas da sessão (sem refeitas) chegaram ao
 *  número, ou o relógio local passou do horário (no mesmo dia de jogo). As derrotas vêm primeiro. */
export function stopHit(rule: StopRule | null | undefined, s: Session | null, now: Date): StopHit | null {
  if (!rule?.enabled || !s) return null;
  const losses = stopLosses(rule.losses);
  if (losses !== null && s.losses >= losses) return { kind: "losses", n: s.losses };
  const until = stopMinutes(rule.until);
  if (until !== null && sinceDayStart(now.getHours() * 60 + now.getMinutes()) >= sinceDayStart(until)) return { kind: "until", at: rule.until! };
  return null;
}

/** "23:00" no formato de hora do idioma ("11:00 PM" em inglês). */
export function clockName(hhmm: string): string {
  const m = stopMinutes(hhmm);
  if (m === null) return hhmm;
  return new Intl.DateTimeFormat(i18n.tag, { hour: "numeric", minute: "2-digit" }).format(new Date(2000, 0, 1, Math.floor(m / 60), m % 60));
}

/** A linha da inicial. */
export const stopText = (hit: StopHit) =>
  hit.kind === "losses" ? t("home.stopLosses", { count: hit.n }) : t("home.stopUntil", { time: clockName(hit.at) });

/** A última partida jogada da sessão (sem refeita), para abrir a análise. */
export const lastPlayed = (s: Session): MatchLine | null => s.games.find((g) => !g.remake) ?? null;
