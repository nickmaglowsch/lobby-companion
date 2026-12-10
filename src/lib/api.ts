// Tipos espelhando o serde do backend (src-tauri/src/app.rs, lola/model.rs, assets.rs, settings.rs).
import { invoke } from "@tauri-apps/api/core";
import { devBrowser, mocked, preview, query } from "./env";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { cdragonUrl } from "./mockIcons";
import { itemWpa, shrunkProb, type Metric } from "./metric";
import { t } from "./i18n/index.svelte";

export interface ItemStat { id: number; wr: number; pr: number; n: number }
export interface Combo { ids: string[]; wr: number; pr: number; n: number }
export interface RuneSet { primary: number[]; secondary: number[]; shards: number[]; wr: number; n: number }
/** Página de runas própria (`own_runes.rs`): várias por campeão, cada uma com nome.
 *  `active` = a escolhida do campeão (vai para o cliente na importação). */
export interface OwnPage {
  championId: number; id: number; name: string; primaryStyle: number; subStyle: number;
  /** 9 runas na ordem do cliente: keystone + 3, 2 secundárias, 3 fragmentos. */
  perks: number[];
  active: boolean;
  /** Segundos desde 1970. */
  savedAt: number;
}
/** Aba de runas: "pick" (mais jogada), "win" (maior WR) ou "own:<id>" (uma página sua). */
export type RuneChoice = "pick" | "win" | `own:${number}`;

export interface Build {
  slug: string;
  /** Vazia no ARAM. */
  lane: string;
  /** Build do ARAM (sem lanes nem confronto). */
  aram: boolean;
  patch: string;
  wr: number;
  pr: number;
  br: number;
  n: number;
  rank: number | null;
  rankTotal: number | null;
  runesPick: RuneSet | null;
  runesWin: RuneSet | null;
  spells: Combo[];
  skillPriority: Combo[];
  skillOrder: string | null;
  startSets: Combo[];
  boots: ItemStat[];
  slots: ItemStat[][];
  lanes: [string, number][];
  /** Preenchido quando é o build contra um campeão específico. */
  vs: VsInfo | null;
  /** Núcleo: 3 primeiros itens (com botas) na ordem de compra, por partidas. */
  core: Combo[];
  /** Itens de maior WR (do maior para o menor). */
  winningItems: ItemStat[];
  /** Itens comprados cedo (primeira volta), por partidas. */
  earlyItems: ItemStat[];
  /** Habilidades até o 6 e até o 10 (letras em `ids`), por partidas. */
  skill6: Combo[];
  skill10: Combo[];
  runeStats: RuneStats | null;
  trend: Trend | null;
  damage: Damage | null;
  /** Cada núcleo de `core` como build (`fit.rs`, `CoreFit`): estilo, o que combina e o que não. */
  coreFit?: CoreFit[];
  /** Só no build do confronto (que não traz núcleos): as builds do geral (`Build::with_general`). */
  general?: GeneralCores | null;
}

/** Um núcleo visto como build: `fit` = itens que combinam; `off` = de dano de outra build. */
/** Núcleos do build geral levados no build do confronto (`GeneralCores`). */
export interface GeneralCores { wr: number; n: number; core: Combo[]; coreFit: CoreFit[] }
export interface CoreFit { style: BuildStyle | null; fit: number[]; off: number[] }

/** `pr` = % das partidas com a runa; `wr` = win rate com ela. */
export interface PerkStat { pr: number; wr: number; n: number }
/** Por lugar na página: árvore primária (e fragmentos de ataque/defesa), secundária e fragmentos do meio. */
export interface RuneStats {
  primary: Record<string, PerkStat>;
  secondary: Record<string, PerkStat>;
  flex: Record<string, PerkStat>;
}
/** WR por dia dos últimos ~30 dias (todos os elos). */
export interface Trend { dates: string[]; wr: number[]; wrs: number[]; n: number[]; wrLast7: number; wrPeriod: number }
/** Dano médio por partida. */
export interface Damage { physical: number; magic: number; true: number }

export interface VsInfo { championId: number; lane: string; usualWr: number }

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

export interface Ally { championId: number; lane: string | null; me: boolean }
export interface BanReason { allyChampionId: number; lane: string; wr: number; baseWr: number; n: number }
/** Um campeão na tier list de uma lane (lolalytics `ep=list`). */
export interface TierEntry { id: number; wr: number; pr: number; br: number; games: number; pctLane: number; defaultLane: string;
  /** Posição e faixa do lolalytics (1 = S+, 2 = S, … 15 = D−); 0 = partidas de menos. */
  rank: number; tier: number }
/** Tier list de uma lane (`tiers.rs`); `lane` vazia = ARAM. */
export interface TierList { lane: string; aram: boolean; avgWr: number; entries: TierEntry[]; pageUrl: string; warning: string | null }
/** Você agora contra a média de outro elo (`versus.rs`). "even" = dentro da variação normal. */
export interface Versus { tier: string; lines: { id: "cs" | "takedowns" | "deaths"; mine: number; reference: number; verdict: Verdict }[] }
/** `tier` só nos bans pela tier list (ninguém do time declarou ainda). */
export interface BanPick { championId: number; gain: number; reasons: BanReason[]; tier: TierEntry | null }
export interface BanAdvice {
  loading: boolean; basedOn: Ally[]; picks: BanPick[]; note: string | null;
  /** Bans pela força geral na sua lane (tier list), sem campeões declarados no time. */
  byTier: boolean; lane: string | null; pageUrl: string | null;
  /** Contra o seu pick: oponentes da sua lane com confronto ruim e pick provável (sem repetir `picks`). */
  lanePicks: BanPick[]; laneFor: Ally | null; laneNote: string | null;
  /** Métrica dos ganhos (`metric.rs`): "wpa" = pontos percentuais de chance; "wr" = pontos de WR. */
  metric: Metric;
}

/** Parte da nota de um pick: contra um inimigo ou com um aliado (pontos já encolhidos pela amostra). */
export interface PickPart { kind: "counter" | "synergy"; championId: number; lane: string; delta: number; wr: number; n: number }
export interface PickSuggestion {
  championId: number; total: number; base: number; wr: number; games: number;
  mastery: number | null; parts: PickPart[];
  /** Traz o tipo de dano que falta ao seu time (só rótulo, `composition::balances`). */
  adds: DamageType | null;
}
export interface PickAdvice {
  loading: boolean; lane: string | null;
  /** "mastery" = seu pool; "tier" = tier list da lane. */
  pool: string;
  suggestions: PickSuggestion[]; enemies: number[]; allies: Ally[]; note: string | null; pageUrl: string | null;
  /** Nenhum inimigo visível na sua lane: as sugestões não contam o confronto (`picks::blind`). */
  blind: boolean;
  /** Métrica de `total`/`base`/`delta`. */
  metric: Metric;
}
export interface SynergyLine { allyChampionId: number; lane: string; wr: number; delta: number; n: number }
export interface SynergyAdvice { championId: number; lane: string; baseWr: number | null; lines: SynergyLine[]; pageUrl: string | null }

export interface Outcome { ok: boolean; msg: string }
export interface ImportReport { runes: Outcome | null; items: Outcome | null; spells: Outcome | null }

/** Modo da sala (`mode.rs`); "mayhem" = ARAM: Desordem; "other" = modo sem dados. */
export type GameMode = "rift" | "aram" | "mayhem" | "other";
/** Carta do ARAM: Desordem (`mayhem.rs`). Sem win rate, que a Riot não permite para augments. */
export interface Augment {
  name: string;
  /** Caminho no cliente (vazio = carta que o cliente não conhece). */
  icon: string;
  rarity: "silver" | "gold" | "prismatic";
  pickRate: number;
  /** Por que está na lista, do mais forte para o mais fraco. */
  tag: "strong" | "combo" | "build" | "class" | "popular";
  /** Não combina com a sua build. */
  off: boolean;
}
/** Estilo da build (`fit.rs`). */
export type BuildStyle = "ap" | "attack" | "ad" | "tank" | "enchanter";
export const BUILD_STYLES: BuildStyle[] = ["ap", "attack", "ad", "tank", "enchanter"];
export interface Cards {
  championId: number; patch: string; date: string;
  prismatic: Augment[]; gold: Augment[]; silver: Augment[];
  combos: { cards: Augment[]; strong: boolean }[];
  avoid: Augment[];
  /** A ordem leva a build em conta; `style` null = build misturada. */
  byBuild: boolean; style: BuildStyle | null;
}
export interface CardAdvice {
  championId: number;
  loading: boolean; cards: Cards | null; note: string | null;
  /** Estilo escolhido na janela (null = o da build em tela). */
  choice: BuildStyle | null;
}
/** ARAM: o seu campeão ou um do banco. `wr` só no ARAM comum; `combos`/`strong` só no Desordem. */
export interface BenchOption { championId: number; mine: boolean; wr: number | null; games: number; combos: number; strong: boolean }
export interface BenchAdvice { loading: boolean; options: BenchOption[]; note: string | null; pageUrl: string | null }

/** Um jogador da partida na janela (`lineup.rs`). `name`/`opgg` só na partida e de quem o jogo mostra. */
export interface LineupMember { championId: number; lane: string | null; me: boolean; name: string | null; opgg: string | null }
export interface Lineup { loading: boolean; allies: LineupMember[]; enemies: LineupMember[]; hiddenAllies: number; hiddenEnemies: number }

export interface Snapshot {
  connected: boolean;
  phase: string;
  /** A regra ativa (`history::active_rule`, `review.rule.<id>`) durante `GameStart`/`InProgress`/`Reconnect`: a janela a
   *  mostra na tela de carregamento. null fora da partida ou sem regra. */
  liveRule?: string | null;
  inChampSelect: boolean;
  /** Na seleção, ainda há ban por fazer. */
  banning: boolean;
  locked: boolean;
  /** É a sua vez de banir: clicar numa sugestão de ban bane no cliente. */
  canBan: boolean;
  /** Ainda não travou: clicar numa sugestão de pick marca o campeão no cliente, sem travar. */
  canPick: boolean;
  /** O seu campeão na seleção (travado, marcado ou declarado); 0 = nenhum. */
  myChampion: number;
  championId: number;
  lane: string | null;
  loading: boolean;
  build: Build | null;
  /** Núcleo escolhido na janela (`core[].ids`); null = o mais jogado. */
  coreChoice?: string[] | null;
  pageUrl: string | null;
  warning: string | null;
  error: string | null;
  import: ImportReport | null;
  vsChampionId: number;
  vsLane: string | null;
  enemyPicks: number[];
  /** Campeões escolhidos ou declarados do seu time (você incluso). */
  allyPicks: number[];
  bans: BanAdvice | null;
  picks: PickAdvice | null;
  synergy: SynergyAdvice | null;
  mode: GameMode;
  cards: CardAdvice | null;
  bench: BenchAdvice | null;
  /** Idioma da janela (locale do cliente, ex. "pt_BR"): configuração, senão o do cliente, senão o do sistema. */
  locale: string;
  /** Nesta seleção o app trocou a tela cheia do jogo por "Sem bordas" (overlay ligado). */
  borderlessSwitched: boolean;
  /** Opção "mostrar todos os timers no minimapa" do jogo, como está em uso; null = não deu para ler. */
  jungleTimers: boolean | null;
  /** Partida que acabou de terminar (a janela abre na análise dela); 0 = nenhuma. */
  postGame: number;
  /** Os dois times da partida em andamento (só na partida; na seleção, `allyPicks`/`enemyPicks`). */
  lineup: Lineup | null;
}

export type DamageType = "physical" | "magic" | "mixed";
export type Defense = "armor" | "magicResist";
export interface TeamMix { physical: number; magic: number; mixed: number; unknown: number; physicalShare: number; magicShare: number }
export interface DefItem { id: number; wr: number; pr: number; n: number; slot: string }
export interface Composition {
  allies: TeamMix;
  enemies: TeamMix;
  types: Record<string, DamageType>;
  need: Defense | null;
  items: DefItem[];
  note: string | null;
}

/** `categories` só nos itens (ex. "Armor", "SpellBlock", "Boots", "Consumable"). */
export interface Named { name: string; icon: string; categories?: string[] }
export interface Champion { id: number; name: string; alias: string }
/** `slots` = runas por fileira (`slots[0]` = keystones). */
export interface Style { id: number; name: string; icon: string; perks: number[]; slots: number[][] }
export interface Assets {
  champions: Record<string, Champion>;
  items: Record<string, Named>;
  perks: Record<string, Named>;
  styles: Style[];
  spells: Record<string, Named>;
  /** Fileiras dos fragmentos: ataque, flexível, defesa. */
  shardSlots: number[][];
}

export interface Settings {
  tier: string;
  region: string;
  patch: string;
  autoImport: boolean;
  importRunes: boolean;
  importItems: boolean;
  importSpells: boolean;
  runeChoice: "pick" | "win";
  minGames: number;
  replaceCurrentPage: boolean;
  flashSlot: number;
  /** Abre a janela na análise quando a partida termina. */
  postGame: boolean;
  suggestBans: boolean;
  suggestPicks: boolean;
  /** Na seleção, o seu histórico contra cada inimigo como oponente de rota (`matchups.rs`). */
  matchupHistory: boolean;
  /** Na seleção, em que fase cada time costuma ser mais forte (`plan.rs`). */
  gamePlan: boolean;
  /** Na seleção, o "Seu plano": hábitos, janela de risco e onde você mais morre, pelas suas partidas (`history.rs`). */
  ownPlan: boolean;
  /** Regra de parada da sessão (desligada por padrão): só avisa, nunca impede de jogar. `losses` = derrotas na sessão
   *  (sem refeitas); `until` = "HH:MM" (horário local); null = esse critério não vale. */
  stopRule: { enabled: boolean; losses: number | null; until: string | null };
  pickPool: "mastery" | "tier";
  /** Métrica das sugestões de ban e pick. */
  metric: Metric;
  checkUpdates: boolean;
  /** "phase" | "grid" | "tabs" | "classic" */
  layout: string;
  /** "" = automático (do cliente do League); senão um locale do cliente ("pt_BR"). */
  language: string;
  /** Último locale lido do cliente (`/riotclient/region-locale`), para quando ele está fechado. */
  clientLocale: string;
  /** Overlay na partida (`overlay.rs`). */
  overlay: OverlaySettings;
  /** Cópia do histórico na nuvem (`backup.rs`): a chave fica na conta Riot, só o arquivo cifrado sobe. */
  cloudBackup: boolean;
  /** Pasta sincronizada da cópia ("" = desligada). Só o backend muda (`backupChooseFolder`). */
  backupDir: string;
}

/** O que deu errado na cópia do histórico (`backup.err.<código>`). */
export type BackupProblem = "noClient" | "noAccount" | "keyRefused" | "network" | "server" | "unreadable" | "newer" | "folder" | "noKey" | "tooSoon";

/** Como está a cópia do histórico (`backup::Status`). */
export interface BackupStatus {
  /** Fim da última rodada com a nuvem que deu certo (ms; 0 = nunca nesta sessão). */
  cloudAt: number;
  cloudError: BackupProblem | null;
  folderAt: number;
  folderError: BackupProblem | null;
  /** Pasta sugerida (a do OneDrive), se houver. */
  suggested: string | null;
}

/** Overlay na partida: cada recurso liga e desliga; posições em fração da tela do jogo. */
export interface OverlaySettings {
  enabled: boolean;
  inhibitors: boolean;
  nextItem: boolean;
  goldDiff: boolean;
  csPerMin: boolean;
  /** Você contra a média de outro elo no mesmo minuto. */
  versus: boolean;
  /** "" = o próximo elo; senão um de `RANK_IDS`. */
  versusTier: string;
  goldGraph: boolean;
  /** Próxima habilidade a subir pela ordem do build importado. */
  skillOrder: boolean;
  /** Volta do dragão e do Barão depois de abatidos. */
  objectives: boolean;
  /** Contagem até a próxima onda com canhão (`waves.rs`). */
  waves: boolean;
  /** Contagem até o nascimento das Vastilarvas e do Arauto. */
  spawns: boolean;
  /** Item contra a composição inimiga (`counter.rs`). */
  counterItems: boolean;
  /** Você contra o inimigo da sua posição (CS, nível, ouro em itens). */
  opponent: boolean;
  /** KDA, participação em abates e visão por minuto. */
  stats: boolean;
  /** Aviso de berloque faltando. */
  trinket: boolean;
  /** Cartas do ARAM: Desordem. */
  cards: boolean;
  /** Marca as cartas oferecidas lendo a tela (`offer.rs`); desligado por padrão. */
  offered: boolean;
  /** Scout dos dois times, no carregamento e com a tecla do placar (`scout.rs`). */
  scout: boolean;
  /** WR da temporada no OP.GG para o scout (manda o Riot ID de quem o jogo mostra); desligado por padrão. */
  opgg: boolean;
  /** Timer dos feitiços inimigos marcado com Alt+clique no placar; desligado por padrão. */
  spells: boolean;
  /** O clique copia o texto para você colar no chat. */
  spellsCopy: boolean;
  /** Código virtual da tecla do placar (9 = Tab). */
  scoreboardKey: number;
  csPos: [number, number] | null;
  itemPos: [number, number] | null;
  cardsPos: [number, number] | null;
  spellsPos: [number, number] | null;
  scoutPos: [number, number] | null;
  /** Foco e avisos de conquista na partida (só exemplo por enquanto). */
  goals: boolean;
  /** Som dos avisos (ligado baixo por padrão) e o volume, 0 a 100. */
  sound: boolean;
  volume: number;
  goalPos: [number, number] | null;
  skillPos: [number, number] | null;
  objectivesPos: [number, number] | null;
  opponentPos: [number, number] | null;
  statsPos: [number, number] | null;
  trinketPos: [number, number] | null;
  /** Tamanho que você deu a cada janelinha no modo de ajuste (multiplica o do tema; sem a chave = 1). */
  sizes: Partial<Record<OverlayWidget, number>>;
  /** Widgets de navegador (`web.rs`). */
  webs: WebWidget[];
}

/** Janelinhas do overlay que se arrastam e mudam de tamanho (`settings::OVERLAY_WIDGETS`). */
export type OverlayWidget = "cs" | "item" | "cards" | "spells" | "scout" | "goal" | "skill" | "objectives" | "opponent" | "stats" | "trinket";

/** Widget de navegador no overlay: uma página fixa numa janelinha própria (`web.rs`). */
export interface WebWidget {
  /** 0 = novo (o backend dá um). */
  id: number;
  name: string;
  url: string;
  /** Código virtual do Windows da tecla que mostra e esconde (0 = nenhuma) e os modificadores (1 Ctrl, 2 Shift, 4 Alt). */
  hotkey: number;
  hotkeyMods: number;
  /** true = fica aberto; false = só com a tecla do placar. */
  pinned: boolean;
  volume: number;
  pos: [number, number] | null;
  /** Tamanho da página em pixels, sem a barra. */
  width: number;
  height: number;
}
/** O que a barra de um widget mostra (`web::BarState`). */
export interface WebBarState { id: number; name: string; url: string; title: string; pinned: boolean; volume: number; hover: boolean; edit: boolean }
/** Limites do tamanho de um widget (`settings::WEB_MIN`/`WEB_MAX`) e quantos cabem. */
export const WEB_MIN = [200, 120] as const;
export const WEB_MAX = [1920, 1440] as const;
export const WEB_LIMIT = 8;

/** Feitiço inimigo que você marcou (`enemy_spells::View`): hora da volta no relógio do jogo. */
export interface EnemySpell { championId: number; spell: number; ready: number; seconds: number; x: number; y: number }

/** Elo de uma fila; `division` 0 = sem divisão (Mestre para cima); `losses` 0 = o cliente pode ter escondido. */
export interface Rank { tier: string; division: number; lp: number; wins: number; losses: number }

export type Ladder = "solo" | "flex";
/** Elo lido num momento (`profile.rs`); `points` = 100 por divisão, 400 por elo. */
export interface RankPoint { t: number; rank: Rank; points: number }
export interface LpChange { delta: number; tier: string; division: number; lp: number }
/** Uma partida sua no histórico. `detail` só depois que o app lê a partida inteira. */
export interface MatchLine {
  id: number; created: number; queue: number; map: number; duration: number; patch: string;
  remake: boolean; win: boolean; champion: number; lane: string;
  kills: number; deaths: number; assists: number;
  cs: number; gold: number; damage: number; taken: number; vision: number; level: number;
  items: number[]; spells: number[]; keystone: number; subStyle: number;
  lp: LpChange | null;
  detail: { kp: number; damageShare: number; opponent: number; cs10: number | null; goldDiff15: number | null; csDiff10: number | null } | null;
}
/** Fim de uma temporada passada: `id` é o número do OP.GG (31 = 2025); 0 = vista só no cliente. */
export interface SeasonEnd { id: number; end: number }
/** O que o cliente diz da temporada; os elos vêm sem PdL. */
export interface ClientSeason {
  id: number; end: number;
  peak: Partial<Record<Ladder, Rank>>; lastEnd: Partial<Record<Ladder, Rank>>; lastPeak: Partial<Record<Ladder, Rank>>;
}
/** Ranqueada com o aviso de PdL (todas as guardadas): um ponto da evolução. */
export interface LpGame { t: number; queue: number; champion: number; win: boolean; lp: LpChange }
export interface Home {
  name: string; tag: string; icon: number; level: number;
  ranks: Partial<Record<Ladder, RankPoint[]>>;
  games: MatchLine[];
  seasons: SeasonEnd[];
  /** Temporada atual no OP.GG (0 = não se sabe). */
  currentSeason: number;
  season: ClientSeason;
  lpGames: LpGame[];
  /** Pontos da análise que se repetem nas suas últimas partidas do Rift (do mais frequente). */
  recurring?: Habit[];
  /** A regra ativa para a próxima partida (a mesma da seleção) e, das partidas em que ela valia, em quantas foi cumprida. */
  rule?: { rule: string; games: number; kept: number } | null;
}
/** Um ponto da análise (`ReviewTip.id`) em `games` das `total` partidas recentes em que a regra vale (`review::recurring`). */
export interface Habit { id: string; games: number; total: number }
// ----- progresso (gamificação, `progress.rs`; no navegador, `mockProgress.ts`) -----
/** Pilar que o jogador treina. Skillshots e comunicação ficaram de fora: nenhuma fonte traz (decisão do usuário em 2026-12-02). */
export type Pillar = "farm" | "lane" | "vision" | "control" | "objectives" | "early" | "mid" | "late" | "ganks" | "map";
/** Um pilar nas suas partidas: a medida que o representa, agora contra antes. Sempre contra você mesmo. */
export interface PillarStat {
  id: Pillar;
  /** Medida (`progress.metric.<metric>`). */
  metric: string;
  lowerBetter: boolean;
  /** Mediana das últimas 20 partidas e das 20 anteriores (null = poucas partidas ou sem dado). */
  now: number | null;
  before: number | null;
  /** Média do próximo elo, quando há. */
  reference: number | null;
  /** Um valor por partida, da mais velha para a mais nova. */
  series: number[];
  /** Quanto a meta desta medida anda de cada vez: menos de meio passo é "igual". */
  step: number;
}
/** Meta do foco: um número concreto, calibrado pela sua mediana. Sobe ao bater 3 das 5 últimas. */
export interface Goal {
  pillar: Pillar;
  metric: string;
  lowerBetter: boolean;
  target: number;
  /** Sua mediana quando a meta começou. */
  start: number;
  /** Quantas vezes a meta já subiu (1 = a primeira). */
  step: number;
  /** Últimas tentativas, da mais velha para a mais nova. */
  tries: { game: number; value: number; hit: boolean }[];
  /** Sugerida pelo app (o pilar seu mais abaixo do próximo elo); senão escolhida por você. */
  suggested: boolean;
  /** Rota da meta (a mais jogada quando o foco foi escolhido): em outra, a partida não é tentativa. null = todas. */
  lane: string | null;
}
/** 0 = ainda não; 1 bronze, 2 prata, 3 ouro. */
export type Medal = 0 | 1 | 2 | 3;
export interface Achievement {
  id: string;
  pillar: Pillar | null;
  medal: Medal;
  /** Bronze, prata e ouro. */
  steps: [number, number, number];
  /** Onde você está: o melhor numa partida ou o total, conforme a conquista. */
  value: number;
  /** Também acende na partida (a API da partida dá o dado). */
  live: boolean;
  /** Quando subiu de medalha pela última vez e em qual partida. */
  unlocked: number | null;
  game: number | null;
}
/** Recorde pessoal (por campeão quando `champion`). */
export interface PersonalBest { id: string; champion: number | null; value: number; game: number; t: number; before: number | null }
export interface ProgressWeek { from: number; hit: number; tried: number }
export interface Progress {
  focus: Goal[];
  pillars: PillarStat[];
  achievements: Achievement[];
  records: PersonalBest[];
  /** Metas batidas por semana, da mais velha para a mais nova. */
  weeks: ProgressWeek[];
  /** Partidas seguidas batendo ao menos uma meta do foco. */
  streak: number;
  bestStreak: number;
  games: number;
  /** O pilar que o app sugere para o foco. */
  suggested: Pillar;
  /** Rota dos pilares (a mais jogada nas 20 últimas do Rift): cada rota tem os seus. null = todas. */
  lane: string | null;
}
/** Nome, descrição e formato de uma conquista. O catálogo mora no repositório
 *  `lobby-companion-achievements` (`achievements.rs`): `text` por arquivo de tradução (`en`, `pt_BR`…),
 *  com `name`, `desc` e as formas de plural (`desc_one`…). */
export interface AchievementInfo {
  id: string;
  format: "int" | "dec1" | "dec2" | "pct" | "signed";
  text: Record<string, Record<string, string>>;
}
/** O que uma partida trouxe para o progresso (bloco da análise). */
export interface GameProgress {
  goals: { pillar: Pillar; metric: string; lowerBetter: boolean; target: number; value: number; hit: boolean; raised: boolean }[];
  unlocked: { id: string; medal: Medal }[];
  records: PersonalBest[];
  /** Cada pilar nesta partida contra a sua mediana. */
  pillars: { id: Pillar; metric: string; lowerBetter: boolean; value: number; median: number; step: number }[];
  streak: number;
}

/** Uma métrica sua contra o próximo elo: taxas por minuto, diferença em fração e o erro padrão dela. */
export interface Gap { id: string; mine: number; reference: number; diff: number; error: number; lowerBetter: boolean; sure: boolean }
export interface Compare { tier: string; games: number; used: number; gaps: Gap[] }

export type Verdict = "good" | "even" | "bad";
export interface ReviewMetric {
  id: string; mine: number; reference: number | null; opponent: number | null; usual: number | null;
  lowerBetter: boolean; verdict: Verdict | null;
}
/** Ponto a melhorar ou destaque; `against`: com o que `target` se compara ("" = não é comparação).
 * `gold`: ouro que rendeu (+) ou custou (−); `chance`: quanto mexeu na chance de vitória (0–1), pelo modelo do app. */
export interface ReviewTip { id: string; value: number; target: number; against: "" | "reference" | "usual" | "opponent"; times: number[]; gold: number | null; chance: number | null }
export interface ReviewRow {
  champion: number; lane: string; ally: boolean; me: boolean; level: number;
  kills: number; deaths: number; assists: number; cs: number; gold: number; damage: number; vision: number; items: number[];
  spells: number[]; keystone: number; subStyle: number;
  /** Participação nos abates do time, 0–1. */
  kp: number;
  taken: number; mitigated: number; heal: number; physical: number; magic: number; trueDamage: number;
  spree: number; multi: number; cc: number; wards: number; wardsKilled: number; controlWards: number;
  goldSpent: number; objectives: number; turrets: number;
  /** Um valor por ponto de `Review.points`. */
  series: Record<SeriesId, number[]>;
}
export type SeriesId = "gold" | "cs" | "level";
export type Objective = "dragon" | "elder" | "baron" | "herald" | "grubs" | "atakhan" | "tower" | "inhibitor";
export interface ReviewSide { kills: number; gold: number; towers: number; dragons: number; barons: number; heralds: number; grubs: number; bans: number[] }
export type DeathKind = "solo" | "ganked" | "caught" | "skirmish" | "teamfight" | "executed";
/** Causa de uma morte, pelo que a timeline mostra (`review::DeathTag`; uma morte pode ter várias ou nenhuma):
 *  `behind` = quem matou tinha 2+ níveis ou muito ouro a mais; `beforeObjective` = o inimigo pegou um objetivo épico
 *  logo depois; `revenge` = morreu de novo logo depois de renascer, no mesmo lugar ou para o mesmo campeão;
 *  `firstInFight` = a primeira do seu time numa briga; `overextended` = do lado inimigo do mapa, sem aliado perto;
 *  `greedy` = com muito ouro sem gastar (o `currentGold` do minuto antes). */
export type DeathTag = "behind" | "beforeObjective" | "revenge" | "firstInFight" | "overextended" | "greedy";
/** O ponto que mais custou na partida (`Review.focus`): `tip` é o id do ponto (`ReviewTip.id`) e `rule`, a regra
 *  gatilho → ação para a próxima (`review.rule.<rule>`): a do ponto ou, se ele é sobre mortes e uma causa se repete
 *  nelas, a da causa (`DeathTag`). `times`: os momentos (ms) do ponto. */
export interface ReviewFocus { tip: string; rule: string; times: number[] }
/** Algo que aconteceu sem você (`review::Missed`): objetivo épico que o inimigo pegou ou luta do seu time, com você
 *  morto (`dead`) ou longe (`distance`, unidades do mapa; 0 se morto). Tempo em ms. */
export interface ReviewMissed { t: number; kind: "objective" | "fight"; objective: Objective | null; dead: boolean; distance: number }
/** Um momento para rever no replay do cliente (ms). */
export interface ReviewMoment { t: number; kind: "firstDeath" | "firstObjectiveLost" | "costliestFight" }
/** A regra que você levou para a partida (`history::active_rule`) e se ela foi cumprida; `games`/`kept`: nas partidas
 *  desde que ela é a ativa (até 10), em quantas valeu e em quantas foi cumprida. */
export interface ReviewRule { rule: string; kept: boolean; games: number; keptGames: number }
/** Ouro que uma morte entregou ou fez perder (`review::Loss`, estimado). */
export interface DeathLoss { kill: number; cs: number; csGold: number; towers: number; towerGold: number; allies: number; alliesGold: number; total: number }
/** Uma morte sua: onde (0–14870, o azul embaixo à esquerda), o tipo, o custo e quanto mexeu na chance de vitória (negativo = custou). */
export interface ReviewDeath {
  t: number; zone: string; x: number; y: number; kind: DeathKind; level: number;
  killers: number[]; allies: number; caught: boolean; lost: Objective | null; loss: DeathLoss; chance: number;
  tags: DeathTag[];
  /** Ouro no bolso no minuto antes da morte (`currentGold` da timeline); null sem o dado. */
  gold: number | null;
}
export interface ReviewSwing {
  from: number; to: number; before: number; after: number; kills: number; deaths: number; died: boolean;
  taken: Objective[]; lost: Objective[];
}
/** Médias por partida do campeão na lane num elo (`lola/averages.rs`); `cs` inclui a selva. */
export interface Averages { n: number; minutes: number; kills: number; deaths: number; assists: number; gold: number; cs: number; damage: number; taken: number }
/** Elos do lolalytics que a análise aceita (`averages::TIERS`). */
export const REVIEW_TIERS = ["iron", "bronze", "silver", "gold", "platinum", "emerald", "diamond", "master", "grandmaster", "challenger"];
/** Análise de uma partida (`review.rs`). Tempos em ms. */
export interface Review {
  id: number; queue: number; rift: boolean; created: number; duration: number; patch: string;
  win: boolean; blue: boolean; champion: number; lane: string; opponent: number;
  lp: LpChange | null;
  reference: { tier: string; averages: Averages; pageUrl: string } | null;
  usualGames: number;
  metrics: ReviewMetric[]; tips: ReviewTip[]; highlights: ReviewTip[];
  /** `referenceCs`: CS da média do elo no ponto, pela forma da curva da rota (`versus::cs_along`). */
  points: { t: number; win: number | null; teamGold: number; laneGold: number | null; referenceCs: number | null }[];
  marks: { t: number; kind: Objective; ally: boolean }[];
  kills: number[]; deaths: ReviewDeath[]; swings: ReviewSwing[]; rows: ReviewRow[];
  mine: ReviewSide; theirs: ReviewSide;
  recurring: Habit[];
  /** Um só ponto em destaque, com a regra para a próxima partida; null sem pontos a melhorar. */
  focus: ReviewFocus | null;
  /** Em derrota no Rift: a fase (rotas 0–14, meio 14–25, fim 25+) em que o ouro do time mais caiu, e quanto (negativo). */
  lostPhase: { phase: GamePhase; gold: number } | null;
  missed: ReviewMissed[];
  /** Até 3 momentos para rever no replay; `close` = a chance de vitória ficou perto dos 50% ("boa para rever"). */
  replay: ReviewMoment[];
  close: boolean;
  /** A regra desta partida e se foi cumprida; null sem regra ativa. */
  rule: ReviewRule | null;
}

/** Um jogador no scout (`scout::Row`): nada que o identifique além do campeão. */
export interface ScoutRow {
  championId: number;
  /** Perfil privado ou escondido pelo jogo: só o campeão. */
  hidden: boolean;
  loading: boolean;
  solo: Rank | null;
  flex: Rank | null;
  /** 3 = três vitórias seguidas; -3 = três derrotas. */
  streak: number;
  /** Partidas recentes com o campeão. */
  games: number;
  wins: number;
  /** Partidas recentes do Rift (todas) e vitórias nelas. */
  recent: number;
  recentWins: number;
  mastery: number | null;
  habit: "main" | "new" | null;
  /** Lane que mais joga, só quando está fora da rota. */
  offRole: string | null;
  /** Temporada no OP.GG: solo = [vitórias, derrotas]; champion = [partidas, vitórias] nas ranqueadas. */
  season: { solo: [number, number] | null; champion: [number, number] | null } | null;
}
/** Um jogador no placar do fim (`postgame.rs`). `name`/`scout` null = escondido pelo jogo ou perfil fechado. */
export interface MatchPlayer { champion: number; ally: boolean; me: boolean; name: string | null; opgg: string | null; scout: ScoutRow | null }
/** `allies` = o seu time, menos você. */
export interface Scout { enemies: ScoutRow[]; hiddenEnemies: number; allies: ScoutRow[]; hiddenAllies: number }

export interface Rect { x: number; y: number; w: number; h: number }

export type ObjectiveKind = "dragon" | "elder" | "dragonOrElder" | "baron" | "grubs" | "herald" | "cannon";

/** Item contra a composição inimiga (`ready` = o ouro já dá): `amount` = itens de cura dos inimigos ("antiheal") ou a parte do dano do tipo (0..1). */
export interface CounterItem { kind: "antiheal" | "armor" | "magicResist"; item: number; cost: number; ready: boolean; amount: number }

/** Seu histórico contra um campeão inimigo como oponente de rota (só as suas partidas guardadas). */
export interface MatchupRecord { championId: number; games: number; wins: number; csDiff10: number | null; goldDiff15: number | null; sameChampion: number }

/** Plano de jogo: WR por fase (cedo, meio, fim) menos o geral, média de cada time (pontos). */
export interface GamePlan {
  allies: [number | null, number | null, number | null];
  enemies: [number | null, number | null, number | null];
  allyCount: number;
  enemyCount: number;
  best: GamePhase | null;
  worst: GamePhase | null;
  /** Menos de 3 campeões com dado em algum time: só os números, sem conselho. */
  preliminary: boolean;
  allyTanks: number;
  enemyTanks: number;
}
export type GamePhase = "early" | "mid" | "late";

/** Um hábito do "Seu plano" (`history::PlanHabit`): `id` é o do ponto da análise (`earlyDeaths`, `caught`, `laneGold`,
 *  `laneCs`), em `games` das `total` partidas recentes. `fixed` = era hábito nas 20 anteriores e não é mais. */
export interface PlanHabit { id: string; games: number; total: number; fixed: boolean }
/** Uma parte das suas mortes: `n` de `total`. */
export interface PlanShare<K> { key: K; n: number; total: number }
/** "Seu plano" na seleção (`history::HistoryPlan`), só das suas partidas do Rift guardadas com as mortes. */
export interface HistoryPlan {
  /** Rota das partidas usadas (`LANES`); null = todas (poucas partidas na rota ou rota desconhecida). */
  lane: string | null;
  /** Partidas e mortes usadas (as mais novas, até 20). */
  games: number;
  deaths: number;
  habits: PlanHabit[];
  /** Onde se concentram as mortes antes dos 15 min: de `from` a `to` (segundos), `deaths` das `early`. */
  riskWindow: { from: number; to: number; deaths: number; early: number } | null;
  /** Zona do mapa onde você mais morre (`zone.*`, do seu ponto de vista). */
  hotspot: PlanShare<string> | null;
  /** Tipo de morte evitável mais comum (solo, emboscada, pego), contado entre as evitáveis: `total` = elas. */
  cause: PlanShare<DeathKind> | null;
  /** Causa (etiqueta) mais comum nas suas mortes etiquetadas: `total` = mortes com a etiqueta calculada. */
  tag: PlanShare<DeathTag> | null;
  /** A regra ativa para a próxima partida (a mesma da inicial e do overlay) e, das partidas em que ela valia, em quantas foi cumprida. */
  rule: { rule: string; games: number; kept: number } | null;
  /** Fase em que o ouro do time mais cai nas suas derrotas (das partidas usadas). */
  lostPhase: PlanShare<GamePhase> | null;
  /** Com o seu campeão nesta rota, em todas as partidas guardadas. */
  champion: { id: number; games: number; wins: number } | null;
}

/** O que a janela do overlay desenha, em pixels físicos da área do jogo (`overlay::Frame`). */
export interface OverlayFrame {
  preview: boolean;
  edit: boolean;
  visible: boolean;
  tab: boolean;
  width: number;
  height: number;
  /** Escala do HUD do jogo (1 = tela de referência 1600×1200). */
  scale: number;
  gameTime: number;
  minimap: Rect | null;
  scoreboard: Rect | null;
  inhibitors: { x: number; y: number; seconds: number; ally: boolean }[];
  /** `part`: componente que o ouro já compra quando o item todo não dá (`cost` é o dele). */
  nextItem: { id: number; cost: number; part?: number } | null;
  /** Próxima habilidade pela ordem do build (`order` = prioridade de maximizar). */
  nextSkill: { key: string; order: string[] } | null;
  /** Volta do dragão/Barão depois de abatidos, nascimento das Vastilarvas e do Arauto e a próxima onda com
   *  canhão; `soon` = último minuto. */
  objectives: { kind: ObjectiveKind; seconds: number; soon: boolean }[];
  /** Itens contra a composição inimiga, do mais urgente ao menos (`cost` = ouro que falta). */
  counters: CounterItem[];
  cs: { total: number; perMin: number } | null;
  versus: Versus | null;
  /** Você menos o inimigo da sua posição. */
  opponent: { alias: string; cs: number; level: number; gold: number } | null;
  stats: { kills: number; deaths: number; assists: number; kda: number; killShare: number | null; visionPerMin: number } | null;
  noTrinket: boolean;
  lanes: { x: number; y: number; gold: number; allyAhead: boolean }[];
  graph: { rect: Rect; points: [number, number][] } | null;
  cards: Cards | null;
  spells: EnemySpell[];
  scout: Scout | null;
  /** Meta do foco em andamento (dado seu: CS, abates, mortes, visão). */
  goal: LiveGoal | null;
  /** Aviso na fila: aparece só em momento calmo (morto ou sem perder vida há uns segundos). */
  toast: LiveToast | null;
  /** Tela de carregamento: só o scout aparece. */
  loading: boolean;
  settings: OverlaySettings;
}

/** A meta do foco durante a partida. `until`: segundos em que ela fecha (CS aos 10 = 600); null = no fim. */
export interface LiveGoal {
  metric: string; lowerBetter: boolean; target: number; value: number; until: number | null;
  /** Projeção no ritmo de agora (ou o valor final, quando fechou). */
  pace: number;
  state: "ahead" | "behind" | "hit" | "missed" | "early";
}
/** `rule`: a regra desta partida (`id` = `review.rule.<id>`), no começo dela; `gold`: ouro no bolso há um tempo (`value`). */
export interface LiveToast { kind: "achievement" | "record" | "goal" | "rule" | "gold"; id: string; medal: Medal; value: number }

/** Uma carta oferecida reconhecida na tela, em pixels físicos da área do jogo (meio e topo da carta). */
export interface Offered {
  x: number; y: number; name: string;
  /** 1 = a melhor das oferecidas; null = carta sem dados. */
  place: number | null;
  tag: Augment["tag"]; avoid: boolean; off: boolean;
}

/** Versão nova no GitHub Releases (`update.rs`). */
export interface UpdateInfo { version: string; current: string; notes: string | null; url: string }
export interface UpdateProgress { downloaded: number; total: number | null }

/** O que o estúdio de temas deixa para as prévias (mesma origem). */
/** Um tema da loja (`store.rs`). */
export interface StoreItem { id: string; name: string; author: string; description: string; colors: string[]; css: boolean; file: string; hash: string; image: string; added: string; updated: string }
export interface PreviewHost { __lcTheme?: unknown; __lcAssets?: Promise<Assets | null>; __lcLocale?: string }
const host = () => window.parent as unknown as PreviewHost;

async function previewAssets(mock: Assets): Promise<Assets> {
  const real = await host().__lcAssets?.catch(() => null);
  return real ? { ...real, champions: { ...mock.champions, ...real.champions } } : mock;
}

let mockAssetsWithIcons: Promise<Assets> | undefined;
let mockBanTurnSet = false;
let mockLang: Promise<void> | undefined;

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!mocked) return invoke<T>(cmd, args);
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
  if (q.get("layout")) m.mockSettings.layout = q.get("layout")!;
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

/** Evento do backend (no navegador, com o mock, nunca chega). */
// No navegador (mock), os eventos do backend vêm de `mockEmit`.
const mockListeners = new Map<string, Set<(payload: unknown) => void>>();
function mockEmit(event: string, payload: unknown) {
  for (const cb of mockListeners.get(event) ?? []) cb(JSON.parse(JSON.stringify(payload)));
}

function on<T>(event: string, cb: (payload: T) => void): Promise<UnlistenFn> {
  if (!mocked) return listen<T>(event, (e) => cb(e.payload));
  const set = mockListeners.get(event) ?? new Set();
  mockListeners.set(event, set);
  const f = cb as (payload: unknown) => void;
  set.add(f);
  return Promise.resolve(() => void set.delete(f));
}

/** Ícones servidos pelo backend a partir do cliente (protocolo `lcu`). */
export function icon(path: string | undefined | null): string {
  if (!path) return "";
  if (devBrowser) return cdragonUrl(path);
  const windows = navigator.userAgent.includes("Windows");
  return (windows ? "http://lcu.localhost" : "lcu://localhost") + path;
}

export function championIcon(id: number): string {
  return icon(`/lol-game-data/assets/v1/champion-icons/${id}.png`);
}

/** Arte do campeão (o backend acha o arquivo no cliente); no navegador, do CommunityDragon. */
export function championSplash(id: number): string {
  return devBrowser ? `https://cdn.communitydragon.org/latest/champion/${id}/splash-art/centered` : icon(`/splash/${id}`);
}

export { pct, pts, num, laneName, phaseName } from "./i18n/index.svelte";

/** Lanes do lolalytics (o nome no idioma da janela vem de `laneName`). */
export const LANE_IDS = ["top", "jungle", "middle", "bottom", "support"];

/** Elos exatos do lolalytics, para a comparação ao vivo. */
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
  const list = build.winningItems ?? [];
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
