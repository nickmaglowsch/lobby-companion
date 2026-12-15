// Regras puras do build em tela, as mesmas do backend: amostra mínima, runas e caminho de habilidades
// (`own_runes.rs`, `Build::min_games`) e os itens do conjunto (`import/itemset.rs`).
import { itemWpa, shrunkProb, type Metric } from "./metric";
import type { Assets, Build, Combo, CoreFit, ItemStat, OwnPage, PerkStat, RuneSet, RuneStats, Style } from "./types";

/** Mesma regra de `Build::min_games` (Rust): no confronto o corte acompanha a amostra. */
export function minGamesFor(build: Build, configured: number): number {
  return build.vs ? Math.min(configured, Math.max(10, Math.floor(build.n / 20))) : configured;
}

/**
 * "Maior WR" (mesma regra de `own_runes::win_page`): a página de maior WR só com `minGames`
 * partidas e o WR encolhido pela amostra (a partir do WR do campeão) acima do da mais jogada;
 * senão, a mais jogada. Sem a mais jogada, a única que há.
 */
export function winRuneSet(build: Build, minGames: number): RuneSet | null {
  const { runesPick: pick, runesWin: win } = build;
  if (pick && win) {
    const s = (r: RuneSet) => shrunkProb(build.wr, r.wr, r.n);
    return win.n < minGames || s(win) <= s(pick) ? pick : win;
  }
  return win ?? pick;
}

/**
 * Caminho de habilidades "melhor" que o mais jogado (`top`): entre os com `minGames` partidas, o
 * de maior WR encolhido pela amostra (a partir do WR do campeão), se for outro, passar o do mais
 * jogado e ganhar dele por ao menos 1 ponto de WR.
 */
export function bestSkillPath(list: Combo[], champWr: number, minGames: number): Combo | null {
  const top = list[0];
  if (!top) return null;
  const s = (c: Combo) => shrunkProb(champWr, c.wr, c.n);
  const best = list.filter((c) => c.n >= minGames).reduce<Combo | null>((a, c) => (!a || s(c) > s(a) ? c : a), null);
  return best && best !== top && s(best) > s(top) && best.wr - top.wr >= 1 ? best : null;
}
// Mesmas regras de `import/itemset.rs` (núcleo, primeira volta, situacionais), para a janela
// mostrar o mesmo que vai para o conjunto de itens.
const NOT_BUILD = ["Consumable", "Trinket", "Jungle"];
const EXTRA_ITEMS = 4;

export function itemHas(assets: Assets | null, id: number, category: string): boolean {
  return assets?.items[id]?.categories?.includes(category) ?? false;
}

function isBuildItem(assets: Assets | null, id: number): boolean {
  return !!assets?.items[id] && !NOT_BUILD.some((c) => itemHas(assets, id, c));
}

/** 0 = combina com o núcleo escolhido, 1 = neutro, 2 = de outra build (`Plan::rank`). */
function fitRank(fit: CoreFit | undefined, id: number): number {
  return fit?.fit.includes(id) ? 0 : fit?.off.includes(id) ? 2 : 1;
}

/** `pick_items`: até 3 com amostra mínima, os que combinam com o núcleo na frente e sem os de outra
 *  build (se só sobram esses, o mais jogado); se nenhum alcança a amostra, o mais jogado. */
function pickItems(list: ItemStat[], assets: Assets | null, minGames: number, fit?: CoreFit): ItemStat[] {
  const known = list.filter((i) => assets?.items[i.id]);
  const pool = known.filter((i) => i.n >= minGames);
  if (!pool.length) return known.slice(0, 1);
  const out = [...pool].sort((a, b) => fitRank(fit, a.id) - fitRank(fit, b.id)).filter((i) => fitRank(fit, i.id) < 2).slice(0, 3);
  return out.length ? out : pool.slice(0, 1);
}

/** Itens de uma posição para mostrar (com os de amostra pequena, apagados): os que combinam com o
 *  núcleo na frente e sem os de outra build, a não ser que só sobrem eles. */
export function slotItems(list: ItemStat[], assets: Assets | null, fit?: CoreFit): ItemStat[] {
  const known = list.filter((i) => assets?.items[i.id]);
  const kept = [...known].sort((a, b) => fitRank(fit, a.id) - fitRank(fit, b.id)).filter((i) => fitRank(fit, i.id) < 2);
  return kept.length ? kept : known;
}

export interface CoreSet { combo: Combo; ids: number[]; fit?: CoreFit }

/** Núcleos com amostra mínima, só com itens conhecidos (o escolhido, ou o 1º, vai para o conjunto). */
export function coreSets(build: Build, assets: Assets | null, minGames: number): CoreSet[] {
  return (build.core ?? [])
    .map((combo, k) => ({ combo, ids: combo.ids.map(Number).filter((id) => assets?.items[id]), fit: build.coreFit?.[k] }))
    .filter((c) => c.combo.n >= minGames && c.ids.length > 0);
}

/** O núcleo escolhido (`Plan::new`): o de `choice` se ainda está na lista, senão o mais jogado. */
export function chosenCore(sets: CoreSet[], choice: string[] | null | undefined): CoreSet | undefined {
  return (choice && sets.find((c) => c.combo.ids.join() === choice.join())) || sets[0];
}

/** Builds para escolher na janela: o núcleo mais jogado de cada estilo, depois os outros, até 3
 *  (na ordem de partidas). */
export function coreOptions(sets: CoreSet[]): CoreSet[] {
  const seen = new Set<string>();
  const first = sets.filter((c) => {
    const k = c.fit?.style ?? "";
    if (!k || seen.has(k)) return false;
    seen.add(k);
    return true;
  });
  const out = [...first, ...sets.filter((c) => !first.includes(c))].slice(0, 3);
  return sets.filter((c) => out.includes(c));
}

/** Primeira volta: `earlyItem` por partidas, sem consumíveis, berloques e o que já está nos inícios. */
export function firstBack(build: Build, assets: Assets | null, minGames: number): ItemStat[] {
  const starts = build.startSets.slice(0, 2).flatMap((s) => s.ids.map(Number));
  return (build.earlyItems ?? [])
    .filter((i) => i.n >= minGames && !starts.includes(i.id) && isBuildItem(assets, i.id))
    .slice(0, EXTRA_ITEMS);
}

/**
 * Situacionais, fora dos escolhidos (slots, botas, núcleo), sem botas e sem itens de outra build. WR: com amostra
 * mínima, pelo WR encolhido pela amostra (a partir do WR do campeão). WPA: maior WPA contra o WR do campeão (sem corte
 * de amostra), só os positivos.
 */
export function situationalItems(build: Build, assets: Assets | null, minGames: number, metric: Metric, core?: CoreSet): ItemStat[] {
  const fit = core?.fit;
  const usual = new Set<number>([...build.slots, build.boots].flatMap((s) => pickItems(s, assets, minGames, fit).map((i) => i.id)));
  core?.ids.forEach((id) => usual.add(id));
  const open = (i: ItemStat) => !usual.has(i.id) && isBuildItem(assets, i.id) && !itemHas(assets, i.id, "Boots") && fitRank(fit, i.id) < 2;
  const list = build.winningItems;
  if (metric === "wr") {
    const w = (i: ItemStat) => shrunkProb(build.wr, i.wr, i.n);
    return list
      .filter((i) => i.n >= minGames && open(i))
      .sort((a, b) => w(b) - w(a) || a.id - b.id)
      .slice(0, EXTRA_ITEMS);
  }
  const score = itemWpa(list, build.wr, false);
  const s = (i: ItemStat) => score.get(i.id) ?? 0;
  return list
    .filter((i) => open(i) && s(i) > 0)
    .sort((a, b) => s(b) - s(a) || a.id - b.id)
    .slice(0, EXTRA_ITEMS);
}

/** A página própria no formato das do lolalytics (sem WR nem amostra). */
export function ownRuneSet(p: OwnPage): RuneSet {
  return { primary: p.perks.slice(0, 4), secondary: p.perks.slice(4, 6), shards: p.perks.slice(6, 9), wr: 0, n: 0 };
}

/** Árvores principal e secundária de uma página (a secundária é a outra árvore com as duas runas dela). */
export function runeTrees(styles: Style[] | undefined, set: RuneSet): [Style | undefined, Style | undefined] {
  const primary = styles?.find((s) => s.perks.includes(set.primary[0]));
  return [primary, styles?.find((s) => s.id !== primary?.id && set.secondary.every((p) => s.perks.includes(p)))];
}

/** WR da runa na posição `i` da página (0–3 primária, 4–5 secundária, 6–8 fragmentos), como em `RuneAlternatives`. */
export function perkStat(stats: RuneStats | null | undefined, id: number, i: number): PerkStat | undefined {
  if (!stats) return undefined;
  const source = i >= 4 && i <= 5 ? stats.secondary : i === 7 ? stats.flex : stats.primary;
  return source[id];
}

export interface RuneDiff { mine: number; other: number; delta: number | null; n: number | null }

/** Runas da sua página que diferem de `other` na mesma posição, com a diferença em pontos de WR. */
export function runeDiffs(mine: RuneSet, other: RuneSet | null, stats: RuneStats | null): RuneDiff[] {
  if (!other) return [];
  const a = [...mine.primary, ...mine.secondary, ...mine.shards];
  const b = [...other.primary, ...other.secondary, ...other.shards];
  return a.flatMap((id, i) => {
    if (id === b[i]) return [];
    const sa = perkStat(stats, id, i);
    const sb = perkStat(stats, b[i], i);
    return [{ mine: id, other: b[i], delta: sa && sb ? sa.wr - sb.wr : null, n: sa?.n ?? null }];
  });
}