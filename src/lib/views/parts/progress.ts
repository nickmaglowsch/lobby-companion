// Nomes e formatos do progresso (foco, pilares, conquistas e recordes), comuns à tela, à inicial, à
// análise da partida e ao overlay. Tudo é contra você mesmo: nada de nota, nível ou ranking.
import type { Achievement, Medal, Pillar } from "$lib/types";
import { fileFor, fixed, i18n, num, pct, t } from "$lib/i18n/index.svelte";
import { achievementInfo } from "./achievements.svelte";

export const PILLARS: Pillar[] = ["farm", "lane", "vision", "control", "objectives", "early", "mid", "late", "ganks", "map"];

type Kind = "int" | "dec1" | "dec2" | "pct" | "signed";
/** Formato de cada medida (pelo id). O das conquistas vem do catálogo delas. */
const KIND: Record<string, Kind> = {
  csMin: "dec1", cs10: "int", csDiff10: "signed", visionMin: "dec2", epicShare: "pct", kp14: "pct", kp: "pct", goldMid: "signed",
  goldDiff15: "signed", deathsLate: "dec1", mapControl: "dec1", controlWards: "dec1", wardsKilled: "dec1", laneTakedowns15: "dec1", caught: "dec1",
};

export function value(id: string, x: number): string {
  return format(KIND[id] ?? "dec1", x);
}

function format(kind: Kind, x: number): string {
  switch (kind) {
    case "int": return num(Math.round(x));
    case "dec2": return fixed(x, 2);
    case "pct": return pct(x * 100);
    case "signed": {
      // O sinal sai do número já arredondado: nada de "−0" nem "+0".
      const n = Math.round(x);
      return `${n > 0 ? "+" : n < 0 ? "−" : ""}${num(Math.abs(n))}`;
    }
    default: return fixed(x, 1);
  }
}

/** Diferença sem sinal (a seta diz a direção): "0,7", "7,0 pp", "260". */
export function change(id: string, d: number): string {
  const x = Math.abs(d);
  switch (KIND[id] ?? "dec1") {
    case "int": case "signed": return num(Math.round(x));
    case "dec2": return fixed(x, 2);
    case "pct": return `${fixed(x * 100, 1)} pp`;
    default: return fixed(x, 1);
  }
}

export const pillarName = (p: Pillar) => t(`pillar.${p}`);
export const metricName = (m: string) => t(`progress.metric.${m}`);
export const medalName = (m: Medal) => (m ? t(`medal.${m}`) : "");
/** Os textos da conquista no idioma da janela (senão em inglês). */
function achTexts(id: string): Record<string, string> | undefined {
  const a = achievementInfo(id);
  return a?.text[fileFor(i18n.locale)] ?? a?.text.en;
}
/** Nome da conquista (do catálogo; sem ele, o id). */
export const achName = (id: string) => achTexts(id)?.name ?? id;
/** "{n} CS aos 10". Com número inteiro vale o plural do idioma ("1 first blood", não "1 first bloods"). */
export function achText(id: string, n: number): string {
  const kind = achievementInfo(id)?.format ?? "dec1";
  const tx = achTexts(id);
  if (!tx) return format(kind, n);
  const plural = kind === "int" ? tx[`desc_${i18n.plural.select(Math.round(n))}`] ?? tx.desc_other : undefined;
  return (plural ?? tx.desc).replaceAll("{n}", format(kind, n));
}

/** "CS aos 10 ≥ 62". */
export const goalText = (metric: string, target: number, lowerBetter: boolean) => `${metricName(metric)} ${lowerBetter ? "≤" : "≥"} ${value(metric, target)}`;

/** Melhorou (true), piorou (false) ou igual (null). A régua é o passo da meta da medida (`step`, o
 * mesmo do `progress.rs`): menos de meio passo é ruído. Em fração, a diferença de CS aos 10 indo de +2
 * para −1 pintaria −150%, e o CS/min de 7,0 para 6,3 (queda de verdade) só −10%. */
export function better(now: number, before: number, lowerBetter: boolean, step: number): boolean | null {
  if (Math.abs(now - before) < Math.max(step, 1e-9) / 2) return null;
  return lowerBetter ? now < before : now > before;
}

/** Próximo degrau de uma conquista (null = completa) e quanto falta, de 0 a 1. */
export function nextStep(a: Achievement): { medal: Medal; at: number; part: number } | null {
  if (a.medal >= 3) return null;
  const steps: number[] = a.steps;
  const at = steps[a.medal] ?? 0;
  const from = a.medal ? (steps[a.medal - 1] ?? 0) : 0;
  return { medal: (a.medal + 1) as Medal, at, part: Math.max(0, Math.min(1, (a.value - from) / Math.max(1e-9, at - from))) };
}

/** Cor de cada medalha (variáveis do tema: as dos elos já existem e combinam com o resto). */
export const MEDAL_COLOR: Record<Medal, string> = { 0: "var(--muted)", 1: "var(--rank-bronze)", 2: "var(--rank-silver)", 3: "var(--rank-gold)" };

/** Som curto dos avisos, sintetizado (nada de arquivo de terceiros): dois toques subindo. */
let ctx: AudioContext | null = null;
export function chime(volume: number, medal: Medal = 1) {
  if (volume <= 0) return;
  try {
    ctx ??= new AudioContext();
    const t0 = ctx.currentTime + 0.01;
    const gain = ctx.createGain();
    gain.connect(ctx.destination);
    const peak = 0.18 * (volume / 100);
    gain.gain.setValueAtTime(0, t0);
    gain.gain.linearRampToValueAtTime(peak, t0 + 0.02);
    gain.gain.exponentialRampToValueAtTime(0.0001, t0 + 0.55);
    // Medalha maior, nota de cima mais alta.
    const notes = [659.25, [783.99, 880, 987.77][Math.max(0, medal - 1)] ?? 783.99];
    notes.forEach((f, i) => {
      const o = ctx!.createOscillator();
      o.type = "triangle";
      o.frequency.value = f;
      o.connect(gain);
      o.start(t0 + i * 0.11);
      o.stop(t0 + 0.6);
    });
  } catch {
    // Sem áudio (prévia, política do navegador): o aviso aparece do mesmo jeito.
  }
}
