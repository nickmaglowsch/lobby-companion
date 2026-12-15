// Comandos e eventos do backend (`invoke`/`listen` do Tauri). No navegador e nas prévias do estúdio
// (`mocked`), os comandos vão para o `mockCall.ts` e os eventos para o `mockBus.ts`.
import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { mocked, preview } from "./env";
import { mockListen } from "./mockBus";
import type {
  AchievementInfo, Assets, BackupStatus, BuildStyle, Compare, Composition, EnemySpell, GameMode, GamePlan, GameProgress, HistoryPlan, Home,
  ImportReport, Ladder, MatchPlayer, MatchupRecord, Offered, OverlayFrame, OverlayWidget, OwnPage, Pillar, Progress, Review, Settings,
  Snapshot, StoreItem, TierList, UpdateInfo, UpdateProgress, WebBarState, WebWidget,
} from "./types";

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  return mocked ? (await import("./mockCall")).mockCall<T>(cmd, args) : invoke<T>(cmd, args);
}

export const api = {
  snapshot: () => call<Snapshot>("get_snapshot"),
  assets: () => call<Assets | null>("get_assets"),
  settings: () => call<Settings>("get_settings"),
  saveSettings: (settings: Settings) => call<void>("save_settings", { settings }),
  lookup: (championId: number, lane: string | null) => call<void>("lookup", { championId, lane }),
  /** Tier list de uma lane (null = ARAM) num elo. */
  tierList: (lane: string | null, tier: string) => call<TierList>("get_tier_list", { lane, tier }),
  /** Build de um campeão da tier list, no modo dela. */
  openBuild: (championId: number, lane: string | null, aram: boolean) => call<void>("open_build", { championId, lane, aram }),
  setVs: (vsChampionId: number | null, vsLane: string | null) => call<void>("set_vs", { vsChampionId, vsLane }),
  /** Modo do build em tela (Summoner's Rift, ARAM, ARAM: Desordem). */
  setMode: (mode: GameMode) => call<void>("set_mode", { mode }),
  /** Estilo de build para as cartas (null = o da build em tela). */
  setCardStyle: (style: BuildStyle | null) => call<void>("set_card_style", { style }),
  /** Núcleo escolhido (ids do `builtBootSet3`; null = o mais jogado): conjunto de itens e overlay seguem ele. */
  setCore: (ids: string[] | null) => call<void>("set_core", { ids }),
  reimport: () => call<ImportReport>("reimport"),
  composition: (allies: number[], enemies: number[]) => call<Composition>("get_composition", { allies, enemies }),
  /** Seu histórico contra os inimigos da seleção (vazio com a opção desligada). */
  matchups: (enemies: number[]) => call<MatchupRecord[]>("get_matchups", { enemies }),
  /** Plano de jogo da composição (null = desligado, fora da seleção ou ARAM). */
  gamePlan: () => call<GamePlan | null>("get_game_plan"),
  /** "Seu plano" pelo seu histórico (null = desligado, fora da seleção do Rift ou sem conta). */
  historyPlan: () => call<HistoryPlan | null>("get_history_plan"),
  /** Na sua vez de banir: marca e trava o ban desse campeão no cliente. */
  banChampion: (championId: number) => call<void>("ban_champion", { championId }),
  /** Marca esse campeão no cliente, sem travar. */
  pickChampion: (championId: number) => call<void>("pick_champion", { championId }),
  /** Liga/desliga, no cliente, a opção dos timers da selva no minimapa do próprio jogo. */
  setJungleTimers: (on: boolean) => call<void>("set_jungle_timers", { on }),
  /** Páginas de runas próprias (todas). */
  ownPages: () => call<OwnPage[]>("get_own_pages"),
  /** Copia a página atual do cliente (só GET) como página sua do campeão: nova (`pageId` null) ou por cima. */
  saveOwnRunes: (championId: number, pageId: number | null, name: string | null) =>
    call<OwnPage[]>("save_own_runes", { championId, pageId, name }),
  /** Página montada na janela (funciona sem o cliente aberto); `pageId` null = nova. */
  saveOwnRunesPage: (championId: number, pageId: number | null, name: string, primaryStyle: number, subStyle: number, perks: number[]) =>
    call<OwnPage[]>("save_own_runes_page", { championId, pageId, name, primaryStyle, subStyle, perks }),
  deleteOwnRunes: (championId: number, pageId: number) => call<OwnPage[]>("delete_own_runes", { championId, pageId }),
  /** Mais jogada / Maior WR / uma página sua no campeão em tela (o backend leva para o cliente). */
  chooseRunes: (choice: "pick" | "win" | "own", pageId: number | null) => call<OwnPage[]>("choose_runes", { choice, pageId }),
  onSnapshot: (cb: (s: Snapshot) => void) => on("snapshot", cb),
  /** Atualização já encontrada nesta execução (a janela é recriada a cada seleção). */
  update: () => call<UpdateInfo | null>("get_update"),
  /** Consulta o GitHub agora. */
  checkUpdate: () => call<UpdateInfo | null>("check_update"),
  /** Baixa, confere a assinatura e instala; o app fecha e o instalador o abre de novo. */
  installUpdate: () => call<void>("install_update"),
  onUpdate: (cb: (u: UpdateInfo) => void) => on("update-available", cb),
  onUpdateProgress: (cb: (p: UpdateProgress) => void) => on("update-progress", cb),
  /** Tela inicial; null = o app ainda não viu nenhuma conta. */
  home: () => call<Home | null>("get_home"),
  /** Lê de novo do cliente o elo e o histórico (chega pelo `onCareer`). */
  refreshHome: () => call<void>("refresh_home"),
  compare: (ladder: Ladder) => call<Compare>("get_compare", { ladder }),
  /** Foco, pilares, conquistas e recordes (só exemplo por enquanto). */
  /** `null` = nenhuma conta vista ainda. */
  progress: () => call<Progress | null>("get_progress"),
  gameProgress: (id: number) => call<GameProgress | null>("game_progress", { id }),
  /** Troca os pilares do foco (1 ou 2); devolve o progresso novo. */
  setFocus: (pillars: Pillar[]) => call<Progress | null>("set_focus", { pillars }),
  /** `tier`: elo da comparação ("diamond"); null = o próximo do seu. */
  review: (id: number, tier: string | null = null) => call<Review>("get_review", { id, tier }),
  /** Nome, elo e hábitos dos jogadores de uma partida sua; só quando o placar abre. `quick` = só
   * nomes e links (em segundos; o elo e o histórico dos dez levam até um minuto no cliente). */
  matchPlayers: (id: number, quick = false) => call<MatchPlayer[]>("match_players", { id, quick }),
  /** A página da partida no OP.GG (com os dez jogadores); null = sem o link ou com o OP.GG desligado. */
  matchOpgg: (id: number) => call<string | null>("match_opgg", { id }),
  onCareer: (cb: () => void) => on("career", cb),
  /** Cópia do histórico (`backup.rs`). Os erros chegam como o código (`BackupProblem`). */
  backupStatus: () => call<BackupStatus>("backup_status"),
  backupNow: () => call<BackupStatus>("backup_now"),
  /** `false` = cancelou o diálogo. */
  backupExport: () => call<boolean>("backup_export"),
  /** `null` = cancelou; senão, quantas partidas entraram. */
  backupImport: () => call<number | null>("backup_import"),
  /** `null` = cancelou; senão, as configurações com a pasta nova. */
  backupChooseFolder: () => call<Settings | null>("backup_choose_folder"),
  backupClearFolder: () => call<Settings>("backup_clear_folder"),
  /** Apaga a cópia da nuvem e a chave da conta, e desliga a opção. */
  backupForgetCloud: () => call<Settings>("backup_forget_cloud"),
  onBackup: (cb: () => void) => on("backup", cb),
  /** Último quadro do overlay (depois chegam pelo `onOverlay`). */
  overlayFrame: () => call<OverlayFrame | null>("overlay_frame"),
  /** Liga/desliga o modo de ajuste do overlay. */
  overlayEdit: (on: boolean) => call<void>("overlay_edit", { on }),
  /** Posição de uma janelinha do overlay, em fração da tela do jogo. */
  saveOverlayPos: (widget: OverlayWidget, x: number, y: number) => call<void>("save_overlay_pos", { widget, x, y }),
  saveOverlaySize: (widget: OverlayWidget, scale: number) => call<void>("save_overlay_size", { widget, scale }),
  /** Com a tecla do placar segurada: caixas das janelinhas (pixels físicos da janela) e se uma está sendo
   *  arrastada. O overlay aceita o mouse só em cima delas. */
  overlayGrab: (boxes: { x: number; y: number; w: number; h: number }[], dragging: boolean) =>
    call<void>("overlay_grab", { boxes, dragging }),
  // ----- temas (`themes.rs`) -----
  /** Tema escolhido: `theme` é o arquivo do usuário (null = um dos oficiais, que vêm da loja). */
  activeTheme: () => call<{ id: string; theme: unknown }>("active_theme"),
  /** Temas do usuário, como estão nos arquivos (`theme` null = não é JSON). */
  themes: () => call<{ file: string; theme: unknown }[]>("list_themes"),
  saveTheme: (id: string, theme: unknown) => call<void>("save_theme", { id, theme }),
  deleteTheme: (id: string) => call<void>("delete_theme", { id }),
  /** Escolhe o tema; `size` é o tamanho da janela que ele pede. */
  chooseTheme: (id: string, size: [number, number] | null) => call<void>("choose_theme", { id, size }),
  openStudio: async () => (mocked ? void (preview || open("/?estudio=1", "_blank")) : call<void>("open_studio")),
  /** Abre a pasta dos temas no Explorer. */
  openThemesFolder: () => call<void>("open_themes_folder"),
  /** Grava um arquivo em Downloads e mostra no Explorer; devolve o caminho. */
  saveDownload: (name: string, base64: string) => call<string>("save_download", { name, base64 }),
  /** Volta as janelinhas do overlay às posições do tema. */
  resetOverlayPos: () => call<void>("reset_overlay_pos"),
  onTheme: (cb: () => void) => on("theme", cb),
  // ----- widgets de navegador (`web.rs`) -----
  webState: (id: number) => call<WebBarState | null>("web_state", { id }),
  webSet: (id: number, change: { pinned?: boolean; volume?: number }) => call<void>("web_set", { id, ...change }),
  webAction: (id: number, action: "back" | "home" | "reload" | "hide") => call<void>("web_action", { id, action }),
  onWebState: (cb: (s: WebBarState) => void) => on("web-state", cb),
  /** A barra mudou um widget (fixar, volume, lugar): a lista nova, para o formulário. */
  onWebWidgets: (cb: (w: WebWidget[]) => void) => on("web-widgets", cb),
  /** Loja de temas: o catálogo, um tema (ainda por conferir) e a foto dele (`data:`, vazia = sem foto). */
  storeItems: (force: boolean) => call<StoreItem[]>("store_items", { force }),
  storeTheme: (id: string) => call<unknown>("store_theme", { id }),
  storeImage: (id: string) => call<string>("store_image", { id }),
  /** Temas oficiais (o principal e o Voltagem) como o backend baixou da loja; vazio = ainda nenhum. */
  officialThemes: () => call<unknown[]>("official_themes"),
  /** Textos e formato das conquistas (catálogo de fora; `achievements` avisa quando muda). */
  achievementCatalog: () => call<AchievementInfo[]>("achievement_catalog"),
  onAchievements: (cb: () => void) => on("achievements", cb),
  onOverlay: (cb: (f: OverlayFrame) => void) => on("overlay", cb),
  onOverlayOffered: (cb: (o: Offered[]) => void) => on("overlay-offered", cb),
  onOverlaySpells: (cb: (v: EnemySpell[]) => void) => on("overlay-spells", cb),
  onOverlayTab: (cb: (down: boolean) => void) => on("overlay-tab", cb),
  /** Versão instalada ("dev" no navegador); o comando do `getVersion` de `@tauri-apps/api/app`. */
  version: () => (mocked ? Promise.resolve("dev") : invoke<string>("plugin:app|version")),
  /** A janela principal já desenhou: o backend mostra ela (nasce escondida para não piscar em branco). */
  mainReady: () => (mocked ? Promise.resolve() : invoke<void>("main_ready")),
  /** Abre o link no navegador do sistema; o comando do `openUrl` de `@tauri-apps/plugin-opener`. */
  openUrl: (url: string) => (mocked ? void open(url, "_blank") : void invoke("plugin:opener|open_url", { url })),
};

/** Evento do backend (no navegador e nas prévias, os do `mockEmit`). */
function on<T>(event: string, cb: (payload: T) => void): Promise<UnlistenFn> {
  if (!mocked) return listen<T>(event, (e) => cb(e.payload));
  return Promise.resolve(mockListen(event, cb as (payload: unknown) => void));
}
