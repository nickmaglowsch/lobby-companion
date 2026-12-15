// Ordem e rótulos das partes de uma sugestão de pick (`PickSuggest.svelte`, `PickList.svelte`), sem estado.
import type { DamageType, PickPart } from "./types";

/** Partes na ordem de mostrar: o confronto direto (counter contra quem está na sua lane) primeiro, depois o
 *  resto na ordem que veio (do maior efeito para o menor). Assim uma sinergia grande de outra lane não tira
 *  o confronto da tela quando a lista é cortada. */
export function orderParts(parts: PickPart[], myLane: string | null | undefined): PickPart[] {
  const direct = (p: PickPart) => p.kind === "counter" && !!myLane && p.lane === myLane;
  return [...parts.filter(direct), ...parts.filter((p) => !direct(p))];
}

/** Chave do rótulo "traz dano mágico/físico" (só rótulo: não muda a nota); null sem rótulo. */
export function addsKey(adds: DamageType | null | undefined): string | null {
  return adds === "magic" ? "pickSuggest.addsMagic" : adds === "physical" ? "pickSuggest.addsPhysical" : null;
}
