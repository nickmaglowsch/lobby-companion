// Banco do ARAM (`BenchList`): a diferença para o seu campeão e onde o banco aparece no layout por fase.
import type { BenchOption, GameMode } from "$lib/types";
import type { Stage } from "$lib/app.svelte";

/** Pontos de WR do campeão para o seu (arredondado a 1 casa, como o WR na tela). O seu, quem não
 *  tem WR (Desordem) ou um banco sem o seu campeão ficam sem diferença. */
export function benchDiff(o: BenchOption, list: BenchOption[]): number | null {
  const mine = list.find((x) => x.mine);
  if (o.mine || o.wr === null || !mine || mine.wr === null) return null;
  return Math.round((o.wr - mine.wr) * 10) / 10;
}

/** Só a diferença de 1 ponto ou mais (para mais ou para menos) ganha cor. */
export const diffTone = (d: number | null): "up" | "down" | null =>
  d === null || Math.abs(d) < 1 ? null : d > 0 ? "up" : "down";

/** Banco no passo do build (layout por fase): no ARAM o campeão vem atribuído e a seleção já cai no
 *  build, mas a troca pelo banco continua sendo a decisão do jogador. Só no ARAM comum: no Desordem a
 *  coluna já tem as cartas e os dois não cabem em 720×636 (lá o banco fica no passo de escolha). */
export const benchOnBuild = (mode: GameMode | undefined, inChampSelect: boolean, options: number) =>
  mode === "aram" && inChampSelect && options > 0;

/** Passo já feito (✓). No ARAM e no Desordem, na seleção, o passo do banco nunca fica feito: a troca
 *  vale até o fim da seleção. */
export const stepDone = (id: Stage, i: number, current: number, aram: boolean, inChampSelect: boolean) =>
  current > i && !(id === "picks" && aram && inChampSelect);
