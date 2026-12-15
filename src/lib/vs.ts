// Seletor do confronto (`VsPicker.svelte`): quem aparece na lista e em que ordem.
import type { Build, Champion } from "./types";

export interface VsOptions {
  /** Inimigos visíveis na seleção, na ordem do cliente. */
  enemies: Champion[];
  /** Os outros campeões em ordem alfabética (já vêm ordenados de `app.champions`). */
  rest: Champion[];
}

/**
 * Inimigos visíveis primeiro, depois todos os outros. O seu próprio campeão não entra (não há
 * confronto consigo mesmo pelo seletor) e ninguém aparece duas vezes. Inimigo sem dados do cliente
 * (id desconhecido) fica de fora.
 */
export function vsOptions(enemyPicks: number[], champions: Champion[], own: number | null | undefined): VsOptions {
  const byId = new Map(champions.map((c) => [c.id, c]));
  const seen = new Set<number>();
  const enemies: Champion[] = [];
  for (const id of enemyPicks) {
    const c = byId.get(id);
    if (!c || id === own || seen.has(id)) continue;
    seen.add(id);
    enemies.push(c);
  }
  return { enemies, rest: champions.filter((c) => c.id !== own && !seen.has(c.id)) };
}

/**
 * O build geral do campeão em tela, para as builds da escolha: o próprio build sem confronto; com
 * um, os núcleos do geral que vêm nele (`general`) ou, sem eles, o último geral do mesmo campeão,
 * lane e modo (senão nenhum: as builds somem até ele chegar).
 */
export function generalOf(build: Build | null, last: Build | null): Build | null {
  if (!build) return null;
  if (!build.vs) return build;
  if (build.general) return { ...build, ...build.general, vs: null, general: null };
  return last && !last.vs && last.slug === build.slug && last.lane === build.lane && last.aram === build.aram ? last : null;
}
