// Comandos do backend no navegador (`npm run dev`) e nas prévias do estúdio: os dados sintéticos do `mock.ts`,
// escolhidos pelos parâmetros do endereço. Só é carregado quando `mocked` (primeiro comando).
import { devBrowser, preview, query } from "./env";
import { mockEmit } from "./mockBus";
import { parentHost as host } from "./previewBridge";
import type { Assets, Ladder, Layout, Pillar, Settings } from "./types";

async function previewAssets(mock: Assets): Promise<Assets> {
  const real = await host().__lcAssets?.catch(() => null);
  return real ? { ...real, champions: { ...mock.champions, ...real.champions } } : mock;
}

let mockAssetsWithIcons: Promise<Assets> | undefined;
let mockBanTurnSet = false;
let mockLang: Promise<void> | undefined;

export async function mockCall<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  const m = await import("./mock");
  // Para ver cada layout e etapa no navegador: ?layout=phase|grid|tabs|classic&fase=bans|picks|build
  const q = query;
  // ?lang=xx_YY: idioma (como se o cliente estivesse nele); sem, pt_BR.
  if (!mockLang) {
    m.mockSettings.clientLocale = q.get("lang") ?? (preview ? host().__lcLocale : undefined) ?? "pt_BR";
    mockLang = m.mockLanguage(m.mockSettings.clientLocale);
    // &parada=1: a regra de parada ligada (3 derrotas: a sessão do exemplo tem 3); &parada=hora: pelo horário (já
    // passou). Uma vez só: o que se mudar no formulário fica.
    const parada = q.get("parada");
    if (parada) m.mockSettings.stopRule = parada === "hora" ? { enabled: true, losses: null, until: `${String(new Date().getHours()).padStart(2, "0")}:00` } : { enabled: true, losses: 3, until: null };
  }
  await mockLang;
  if (cmd === "save_settings") {
    // Como o backend: idioma escolhido, senão o do "cliente".
    const s = (args as { settings: Settings }).settings;
    Object.assign(m.mockSettings, s, { clientLocale: m.mockSettings.clientLocale });
    await m.mockLanguage(s.language || m.mockSettings.clientLocale);
    return undefined as T;
  }
  if (q.get("layout")) m.mockSettings.layout = q.get("layout") as Layout;
  const fase = q.get("fase");
  if (fase) Object.assign(m.mockSnapshot, { banning: fase === "bans", locked: fase === "build", canPick: fase !== "build" });
  // Primeira consulta com ?fase=bans: é a sua vez de banir (depois o mock segue o clique).
  if (fase === "bans" && !mockBanTurnSet) {
    mockBanTurnSet = true;
    m.mockSnapshot.canBan = true;
  }
  // ?modo=aram|mayhem: a janela como numa sala desse modo.
  const modo = q.get("modo");
  if (modo === "aram" || modo === "mayhem") await m.mockAram(modo);
  if (cmd === "ban_champion") {
    m.mockSnapshot.canBan = false;
    return undefined as T;
  }
  if (cmd === "pick_champion") {
    m.mockSnapshot.myChampion = args?.championId as number;
    return undefined as T;
  }
  if (cmd === "set_core") {
    m.mockSnapshot.coreChoice = (args?.ids as string[] | null) ?? null;
    return undefined as T;
  }
  if (cmd === "set_vs") {
    m.mockVs((args?.vsChampionId as number | null) ?? null, (args?.vsLane as string | null) ?? null);
    mockEmit("snapshot", m.mockSnapshot);
    return undefined as T;
  }
  if (cmd === "set_jungle_timers") {
    m.mockSnapshot.jungleTimers = !!args?.on;
    return undefined as T;
  }
  // ?offline=1: só a janela aberta, sem o cliente do League (montar a página no app).
  if (q.get("offline") === "1") Object.assign(m.mockSnapshot, { connected: false, phase: "None", inChampSelect: false, canBan: false });
  // &cegas=1: o oponente da sua lane ainda não apareceu (aviso nas sugestões de pick).
  if (q.get("cegas") === "1" && m.mockSnapshot.picks) m.mockSnapshot.picks.blind = true;
  // &jogo=1: a partida começou (os times com nomes inventados, `lineup.rs`, e a regra desta partida em cima deles).
  if (q.get("jogo") === "1") Object.assign(m.mockSnapshot, { phase: "InProgress", inChampSelect: false, canBan: false, canPick: false, banning: false, lineup: m.mockLineup, liveRule: "beforeObjective" });
  if (["get_own_pages", "save_own_runes", "save_own_runes_page", "delete_own_runes", "choose_runes"].includes(cmd)) {
    return m.mockOwnCommand(cmd, args ?? {}) as T;
  }
  if (cmd === "get_assets") {
    // Na prévia do estúdio, nomes e ícones são os que o app já tem do cliente.
    return (await (mockAssetsWithIcons ??= devBrowser ? import("./mockIcons").then((x) => x.withIcons(m.mockAssets)) : previewAssets(m.mockAssets))) as T;
  }
  // ?tela=inicio|tiers|partida: a tela inicial, a tier list ou a de fim de partida (sem ela, a da seleção).
  const tela = q.get("tela");
  if (tela) Object.assign(m.mockSnapshot, { inChampSelect: false, canBan: false, phase: tela === "partida" ? "EndOfGame" : "None", postGame: tela === "partida" ? 1 : 0 });
  if (cmd === "get_tier_list") return m.mockTiers(args?.lane as string | null) as T;
  if (cmd === "open_build") {
    Object.assign(m.mockSnapshot, { championId: args?.championId });
    return undefined as T;
  }
  if (cmd === "match_opgg") return `https://op.gg/lol/summoners/br/Exemplo-BR1/matches/exemplo=/${args?.id}` as T;
  if (["get_home", "get_compare", "get_review", "match_players"].includes(cmd)) {
    const p = await import("./mockProfile");
    if (cmd === "get_home") return p.mockHome as T;
    if (cmd === "match_players") return p.mockMatchPlayers(args?.id as number) as T;
    if (cmd === "get_compare") return p.mockCompare(args?.ladder as Ladder) as T;
    return p.mockReview(args?.id as number, (args?.tier as string | null) ?? null) as T;
  }
  if (cmd === "achievement_catalog") return (await import("./mockProgress")).mockAchievementCatalog() as T;
  if (cmd === "get_progress" || cmd === "game_progress" || cmd === "set_focus") {
    const p = await import("./mockProgress");
    if (cmd === "set_focus") return p.mockSetFocus(args?.pillars as Pillar[]) as T;
    return (cmd === "get_progress" ? p.mockProgress : p.mockGameProgress(args?.id as number)) as T;
  }
  if (cmd.startsWith("store_")) return (await import("./mockStore")).mockStore(cmd, args ?? {}) as T;
  if (["active_theme", "list_themes", "save_theme", "delete_theme", "choose_theme", "save_download", "open_themes_folder", "reset_overlay_pos", "official_themes"].includes(cmd)) {
    return m.mockThemes(cmd, args ?? {}) as T;
  }
  const fake: Record<string, unknown> = {
    get_snapshot: m.mockSnapshot,
    get_settings: m.mockSettings,
    reimport: m.mockSnapshot.import,
    get_composition: m.mockComposition,
    get_matchups: m.mockMatchups,
    // &plano=preliminar: o plano com poucos campeões (só os números, sem conselho).
    get_game_plan: q.get("plano") === "preliminar" ? m.mockGamePlanPreliminary : m.mockGamePlan,
    // &seuplano=poucas: o "Seu plano" com menos de 5 partidas (a linha neutra).
    get_history_plan: q.get("seuplano") === "poucas" ? m.mockHistoryPlanFew : m.mockHistoryPlan,
    // Aviso de versão nova só com ?update=1 (os prints da landing page saem sem ele).
    get_update: q.get("update") === "1" ? m.mockUpdate : null,
    // &copia=erro: a cópia na nuvem com o cliente fechado.
    backup_status: m.mockBackupStatus(q.get("copia")),
    backup_now: m.mockBackupStatus(q.get("copia")),
    backup_export: true,
    backup_import: 12,
    backup_choose_folder: { ...m.mockSettings, backupDir: "C:/Users/voce/OneDrive/Lobby Companion" },
    backup_clear_folder: { ...m.mockSettings, backupDir: "" },
    backup_forget_cloud: { ...m.mockSettings, cloudBackup: false },
    check_update: m.mockUpdate,
    // ?web=<id>: a barra de um widget de navegador, com o mouse em cima.
    web_state: { id: Number(q.get("web")) || 1, name: "Spotify", url: "https://open.spotify.com/", title: "Spotify – Web Player", pinned: true, volume: 40, hover: true, edit: false },
    // ?overlay=1: a janela do overlay com o quadro de exemplo (1920×1080); &edit=0 sem o modo de
    // ajuste, &tab=0 sem o que depende da tecla do placar.
    overlay_frame: {
      ...m.mockOverlay,
      edit: q.get("edit") !== "0",
      preview: q.get("edit") !== "0",
      settings: { ...m.mockSettings.overlay, spells: q.get("feiticos") === "1", goals: q.get("foco") === "1" },
      // &foco=1: a meta do foco e o aviso de conquista (os prints do site saem sem eles); &aviso=regra|ouro troca o
      // aviso pelo da regra desta partida ou pelo do ouro no bolso.
      ...(q.get("foco") === "1" ? {} : { goal: null, toast: null }),
      ...(q.get("foco") === "1" && q.get("aviso") === "regra" ? { toast: { kind: "rule", id: "beforeObjective", medal: 0, value: 0 } } : {}),
      ...(q.get("foco") === "1" && q.get("aviso") === "ouro" ? { toast: { kind: "gold", id: "gold", medal: 0, value: 1650 } } : {}),
      // ?opgg=1: o scout com a temporada do OP.GG (números inventados).
      ...(q.get("opgg") === "1" ? { scout: m.mockOpgg() } : {}),
      // ?carregando=1: a tela de carregamento (só o scout).
      ...(q.get("carregando") === "1" ? { loading: true, edit: false, preview: false, minimap: null, inhibitors: [], nextItem: null, cs: null, versus: null, lanes: [], graph: null, spells: [] } : {}),
    },
  };
  return fake[cmd] as T;
}
