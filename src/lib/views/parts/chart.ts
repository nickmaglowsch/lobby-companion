// Eixos dos gráficos de linha (resumo, linha do tempo e campeões da partida): as marcas de 5 em 5
// minutos e o passo da escala dos valores. Cada gráfico passa a própria régua, que o desenho dele não muda.

/** Marcas de 5 em 5 minutos (5, 10, …) antes do fim. `end` e `margin` vêm na unidade de `unit` (1 = minutos,
 *  60000 = ms): a última marca fica a mais de `margin` do fim (com `inclusive`, pode ficar a exatamente `margin`).
 *  Devolve os minutos. */
export function minuteTicks(end: number, { unit = 1, margin = 0, inclusive = false }: { unit?: number; margin?: number; inclusive?: boolean } = {}): number[] {
  const out: number[] = [];
  for (let m = 5; inclusive ? m * unit <= end - margin : m * unit < end - margin; m += 5) out.push(m);
  return out;
}

/** Um degrau da régua: `step` vale para valores até `upTo`. */
export interface Rung { step: number; upTo: number }

/** Degraus em que cada passo cabe até `ticks` marcas (`value / step <= ticks`). */
export const rungs = (steps: number[], ticks: number): Rung[] => steps.map((step) => ({ step, upTo: step * ticks }));

/** Passo da escala para `value`: o do primeiro degrau que o comporta; acima de todos, `fallback`. */
export function niceStep(value: number, ladder: readonly Rung[], fallback: number): number {
  return ladder.find((r) => value <= r.upTo)?.step ?? fallback;
}
