// Opções dos filtros e seletores (lanes, elos, regiões e períodos do lolalytics).
import { t } from "./i18n/index.svelte";

/** Lanes do lolalytics (o nome no idioma da janela vem de `laneName`). */
export const LANE_IDS = ["top", "jungle", "middle", "bottom", "support"];

/** Elos exatos do lolalytics: a comparação ao vivo e a da análise (`averages::TIERS`). */
export const RANK_IDS = ["iron", "bronze", "silver", "gold", "platinum", "emerald", "diamond", "master", "grandmaster", "challenger"];

/** Filtros de elo (os nomes vêm da tradução). */
export const tiers = (): [string, string][] =>
  ["emerald_plus", "platinum_plus", "gold_plus", "diamond_plus", "d2_plus", "master_plus", "all"].map((v) => [v, t(`tier.${v}`)]);

export const regions = (): [string, string][] => [
  ["all", t("region.all")],
  ["br", "BR"],
  ["na", "NA"],
  ["euw", "EUW"],
  ["kr", "KR"],
];

export const patches = (): [string, string][] => [
  ["", t("patch.current")],
  ["7", t("patch.days", { count: 7 })],
  ["30", t("patch.days", { count: 30 })],
];
