// Telas que o estúdio sabe mostrar, com os parâmetros que o modo de exemplo (`mock.ts`) entende.
import { t } from "$lib/i18n/index.svelte";

export interface PreviewScreen {
  id: string;
  group: "window" | "draft" | "overlay";
  query: string;
  label: () => string;
  /** Layout clássico: a janela dele é estreita. */
  classic?: boolean;
  /** Tela do overlay em que dá para arrastar as janelinhas. */
  movable?: boolean;
}

const after = (tab: string) => () => `${t("nav.match")} · ${t(`review.${tab}`)}`;

export const SCREENS: PreviewScreen[] = [
  { id: "home", group: "window", query: "tela=inicio", label: () => t("nav.home") },
  { id: "tiers", group: "window", query: "tela=tiers", label: () => t("nav.tiers") },
  { id: "match", group: "window", query: "tela=partida&aba=summary", label: after("summary") },
  { id: "scoreboard", group: "window", query: "tela=partida&aba=scoreboard", label: after("scoreboard") },
  { id: "stats", group: "window", query: "tela=partida&aba=stats", label: after("stats") },
  { id: "graphs", group: "window", query: "tela=partida&aba=graphs", label: after("graphs") },
  { id: "timeline", group: "window", query: "tela=partida&aba=timeline", label: after("timeline") },
  { id: "settings", group: "window", query: "tela=inicio&dialogo=config", label: () => t("parts.settings") },
  { id: "runes", group: "window", query: "fase=build&dialogo=runas", label: () => t("common.runes") },
  { id: "update", group: "window", query: "tela=inicio&update=1", label: () => t("themes.screenUpdate") },
  { id: "bans", group: "draft", query: "fase=bans", label: () => t("views.bans") },
  { id: "picks", group: "draft", query: "fase=picks", label: () => t("vPhase.pick") },
  { id: "build", group: "draft", query: "fase=build", label: () => t("views.build") },
  { id: "grid", group: "draft", query: "fase=build&layout=grid", label: () => t("layout.grid") },
  { id: "tabs", group: "draft", query: "fase=build&layout=tabs", label: () => t("layout.tabs") },
  { id: "classic", group: "draft", query: "fase=build&layout=classic", label: () => t("layout.classic"), classic: true },
  { id: "aram", group: "draft", query: "modo=aram&fase=picks&layout=phase", label: () => t("mode.aram") },
  { id: "mayhem", group: "draft", query: "modo=mayhem&fase=build&layout=grid", label: () => t("mode.mayhem") },
  { id: "ov-game", group: "overlay", query: "overlay=1&feiticos=1&tab=0", label: () => t("themes.ovGame"), movable: true },
  { id: "ov-tab", group: "overlay", query: "overlay=1", label: () => t("themes.ovTab"), movable: true },
  { id: "ov-loading", group: "overlay", query: "overlay=1&carregando=1", label: () => t("phase.GameStart") },
  { id: "ov-mayhem", group: "overlay", query: "overlay=1&modo=mayhem&ofertas=1", label: () => t("mode.mayhem"), movable: true },
];
