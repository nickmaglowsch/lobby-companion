// Estado da janela e ações, compartilhados pelos layouts (Clássico, Grade, Abas, Por fase).
// Os dados vêm do backend (`api`): snapshot do cliente + build do lolalytics, assets e configurações.
import { warmIcons } from "$lib/warm";
import { api } from "./api";
import { chosenCore, coreOptions as coreChoices, coreSets, firstBack, minGamesFor, ownRuneSet, situationalItems, slotItems as orderSlot, winRuneSet, type CoreSet } from "./buildRules";
import type { Assets, Build, Pillar, Progress, Compare, Home, Ladder, Layout, Review, Champion, Combo, Composition, GamePlan, HistoryPlan, MatchupRecord, ItemStat, GameMode, OwnPage, RuneChoice, Settings, Snapshot, TierList } from "./types";
import { findChampion } from "./champSearch";
import { mocked, query } from "./env";
import { theme } from "./theme/theme.svelte";
import { compare, laneName, setLocale, t } from "./i18n/index.svelte";
import { comboWpa, scoreText, type Metric } from "./metric";
import { insightRequest } from "./views/parts/insights";
import { generalOf } from "./vs";

/** Onde o "Depois" do aviso de versão nova guarda a versão adiada (`UpdateBanner`). */
export const UPDATE_SNOOZE_KEY = "lc-update-later";

/** Layouts com o nome no idioma da janela. */
export const layouts = (): [Layout, string][] =>
  (["phase", "grid", "tabs", "classic"] as Layout[]).map((l) => [l, t(`layout.${l}`)]);

/** Etapa da seleção para os layouts de uma tela: bans → escolha → build (ou fora da seleção).
 *  "cards" (cartas do ARAM: Desordem) só se escolhe à mão. */
export type Stage = "bans" | "picks" | "build" | "cards" | "idle";

/** Tela da janela: inicial, tier list, análise de uma partida ou a da seleção (build, bans, picks). */
export type Screen = "home" | "rank" | "tiers" | "match" | "live" | "progress";
/** Coluna que ordena a tier list. */
export type TierSort = "rank" | "name" | "wr" | "delta" | "pr" | "br" | "pctLane" | "games";

class AppState {
  snap = $state<Snapshot | null>(null);
  assets = $state<Assets | null>(null);
  settings = $state<Settings | null>(null);
  version = $state("");
  importing = $state(false);
  importError = $state<string | null>(null);
  /** Lane do confronto escolhida na janela (null = a do snapshot/build). */
  vsLaneChoice = $state<string | null>(null);
  /** O último build geral (sem confronto) que veio do backend: com um inimigo escolhido, as builds
   *  dele continuam na escolha (o build do confronto não traz núcleos). */
  private lastGeneral = $state.raw<Build | null>(null);
  settingsOpen = $state(false);
  updateCheck = $state<string | null>(null);
  composition = $state<Composition | null>(null);
  /** Na seleção: plano de jogo da composição (`planBusy` = buscando no lolalytics) e o seu histórico contra os inimigos. */
  gamePlan = $state<GamePlan | null>(null);
  planBusy = $state(false);
  /** O plano não veio (erro no backend ou no lolalytics). */
  planError = $state(false);
  matchups = $state<MatchupRecord[]>([]);
  /** O histórico foi pedido (a opção vale agora): lista vazia = nenhuma partida sua contra eles. */
  matchupsAsked = $state(false);
  /** "Seu plano": o que o seu histórico diz (hábitos, janela de risco, onde e como você morre); null = desligado,
   *  fora da seleção do Rift ou sem conta. */
  historyPlan = $state<HistoryPlan | null>(null);
  /** Algo do plano, do seu plano ou do histórico para mostrar (os layouts só abrem o bloco com isso). */
  insights = $derived(!!this.gamePlan || this.planBusy || this.planError || this.matchups.length > 0 || !!this.historyPlan);
  /** Páginas de runas próprias (todas); a do build em tela é `ownPage`. */
  ownPages = $state<OwnPage[]>([]);
  ownBusy = $state(false);
  /** Editor da página própria aberto (funciona sem o cliente): `pageId` null = página nova. */
  editor = $state<{ pageId: number | null } | null>(null);
  ownError = $state<string | null>(null);
  /** Campeão sendo banido agora (clique na sugestão) e o erro do último ban. */
  banBusy = $state<number | null>(null);
  banError = $state<string | null>(null);
  /** Erro da última pré-seleção (clique numa sugestão de pick). */
  pickError = $state<string | null>(null);
  private pickSeq = 0;
  /** Troca da opção dos timers da selva em andamento e o erro da última. */
  timersBusy = $state(false);
  timersError = $state<string | null>(null);
  screen = $state<Screen>("home");
  home = $state<Home | null>(null);
  ladder = $state<Ladder>("solo");
  /** Comparação com o próximo elo da fila escolhida. */
  compare = $state<Compare | null>(null);
  compareBusy = $state(false);
  compareError = $state<string | null>(null);
  /** Partida em análise. */
  matchId = $state(0);
  /** Elo escolhido para comparar na análise (null = o próximo do seu). */
  reviewTier = $state<string | null>(null);
  /** A análise está sendo (re)carregada, por exemplo depois de trocar o elo. */
  reviewLoading = $state(false);
  review = $state<Review | null>(null);
  /** Foco, pilares, conquistas e recordes (inicial e tela de progresso). */
  progress = $state<Progress | null>(null);
  progressError = $state<string | null>(null);
  reviewError = $state<string | null>(null);
  /** Tier list: lane ("aram" = ARAM; "" = ainda não escolhida), elo, busca, ordem e rolagem (ficam ao
   *  ir para um build e voltar). */
  tierLane = $state("");
  /** Elo escolhido na tela; "" = o das configurações. */
  private tierChoice = $state("");
  tierElo = $derived(this.tierChoice || this.settings?.tier || "emerald_plus");
  tierFilter = $state("");
  tierScroll = 0;
  tierList = $state.raw<TierList | null>(null);
  tierBusy = $state(false);
  tierError = $state<string | null>(null);
  tierSort = $state<TierSort>("rank");
  tierDown = $state(false);
  private tierSeq = 0;
  /** Do que é a lista em tela (lane, elo, região e período) e quando ela veio. */
  private tierKey = "";
  private tierAt = 0;
  private compareSeq = 0;
  private reviewSeq = 0;
  private compSeq = 0;
  private savedLanguage = "";
  private compKey = "";
  private insightSeq = 0;
  private insightKey = "";
  /** `get_assets` em andamento (um por vez, até vir). */
  private assetsLoad: Promise<void> | null = null;
  /** Gravações (configurações e páginas próprias) uma depois da outra, na ordem dos cliques. */
  private queue: Promise<unknown> = Promise.resolve();
  private ownSeq = 0;
  private updateSeq = 0;

  build = $derived(this.snap?.build ?? null);
  mode = $derived<GameMode>(this.snap?.mode ?? "rift");
  /** ARAM ou ARAM: Desordem: sem bans, lanes nem confronto. */
  aram = $derived(this.mode === "aram" || this.mode === "mayhem");
  champ = $derived(this.snap && this.assets ? this.assets.champions[this.snap.championId] : undefined);
  champions = $derived<Champion[]>(
    this.assets ? Object.values(this.assets.champions).sort((a, b) => compare(a.name, b.name)) : [],
  );
  /** O da configuração ou, fora do clássico (que tem outro tamanho de janela), o que o tema pede. */
  layout = $derived<Layout>(
    (this.settings?.layout !== "classic" && !query.get("layout") && (theme.t.draft.layout as Layout)) || this.settings?.layout || "phase",
  );
  /** Ação no cliente esperando a confirmação (tema de outra pessoa com CSS próprio). */
  ask = $state.raw<{ text: string; run: () => void } | null>(null);
  /** Suas páginas do campeão em tela (cada uma vira uma opção ao lado de Mais jogada e Maior WR). */
  championPages = $derived(this.ownPages.filter((p) => p.championId === this.snap?.championId));
  /** A escolhida do campeão em tela (vai para o cliente), se houver. */
  ownPage = $derived(this.championPages.find((p) => p.active) ?? null);
  runeTab = $derived<RuneChoice>(this.ownPage ? `own:${this.ownPage.id}` : this.settings?.runeChoice ?? "pick");
  /** Métrica escolhida (o botão); os números de bans e picks vêm com a métrica de cada conta (`bans.metric`). */
  metric = $derived<Metric>(this.settings?.metric ?? "wpa");
  minGames = $derived(
    this.build ? minGamesFor(this.build, this.settings?.minGames ?? 200) : this.settings?.minGames ?? 200,
  );
  /** A página em tela: a sua, a Mais jogada ou a Maior WR (com amostra: `winRuneSet`, a mesma da importação). */
  runeSet = $derived(
    !this.build ? null
    : this.ownPage ? ownRuneSet(this.ownPage)
    : this.runeTab === "win" ? winRuneSet(this.build, this.minGames)
    : this.build.runesPick,
  );
  /** Lanes do build com ao menos 1% das partidas (o menu de troca de lane). */
  lanes = $derived(this.build?.lanes.filter(([, p]) => p >= 1) ?? []);
  /** Núcleos, primeira volta e situacionais do build em tela (mesmas regras do conjunto de itens). */
  cores = $derived(this.build ? coreSets(this.build, this.assets, this.minGames) : []);
  /** O núcleo escolhido na janela (ou o mais jogado): o conjunto de itens e o overlay seguem ele. */
  core = $derived(chosenCore(this.cores, this.snap?.coreChoice));
  /** Builds para escolher (uma por estilo primeiro); com menos de 2, não há escolha. */
  coreOptions = $derived(coreChoices(this.cores));
  /** O build geral do campeão em tela (o próprio, sem confronto; o último geral, com um). */
  generalBuild = $derived(generalOf(this.build, this.lastGeneral));
  /** Builds da escolha (`CorePicker`): as do build geral, mesmo com um confronto escolhido. */
  buildOptions = $derived(
    this.generalBuild ? coreChoices(coreSets(this.generalBuild, this.assets, minGamesFor(this.generalBuild, this.settings?.minGames ?? 200))) : [],
  );
  /** Dá para escolher o build contra um inimigo (só no Rift). */
  canVs = $derived(!!this.build && !this.build.aram);
  firstBackItems = $derived(this.build ? firstBack(this.build, this.assets, this.minGames) : []);
  situational = $derived(this.build ? situationalItems(this.build, this.assets, this.minGames, this.metric, this.core) : []);
  /** Itens de uma posição como vão para o conjunto: os que combinam com a build na frente, sem os de outra. */
  slotItems = (list: ItemStat[]) => orderSlot(list, this.assets, this.core?.fit);
  vsLane = $derived(this.vsLaneChoice ?? this.snap?.vsLane ?? this.build?.vs?.lane ?? this.build?.lane ?? null);
  /** Itens de defesa do build contra o dano do time inimigo (destacados nas listas de itens). */
  defHighlight = $derived(this.composition?.items.map((i) => i.id) ?? []);
  stage = $derived<Stage>(
    !this.snap?.inChampSelect
      ? this.build ? "build" : "idle"
      : this.snap.banning ? "bans" : this.snap.locked ? "build" : "picks",
  );

  /** Número do início `i` (WR ou WPA contra o início típico). */
  startText = (i: number) => {
    const b = this.build;
    const s = b?.startSets[i];
    return b && s ? scoreText(this.metric, s.wr, comboWpa(b.startSets, b.wr)[i]) : "";
  };

  /** Número de um núcleo (WR ou WPA contra o núcleo típico). */
  coreText = (c: Combo) => {
    const b = this.generalBuild ?? this.build;
    if (!b) return "";
    const list = b.core;
    const k = list.findIndex((x) => x.ids.join() === c.ids.join());
    return scoreText(this.metric, c.wr, k >= 0 ? comboWpa(list, b.wr)[k] : undefined);
  };

  /** Nome de uma build na escolha: o estilo do núcleo (repetido ganha número) ou "Mista". */
  coreName = (c: CoreSet) => {
    const opts = this.buildOptions;
    const name = (x: CoreSet) => (x.fit?.style ? t(`cards.style.${x.fit.style}`) : t("coreChoice.mixed"));
    const same = opts.filter((x) => name(x) === name(c));
    // Pelos itens, não pelo objeto: fora de um efeito, `coreOptions` é recalculado e vem com objetos novos.
    const at = same.findIndex((x) => x.combo.ids.join() === c.combo.ids.join());
    return same.length > 1 ? `${name(c)} ${at + 1}` : name(c);
  };

  /** Escolhe a build pelo núcleo (o mais jogado volta a ser "nenhuma escolha"); com um confronto
   *  escolhido, volta ao build geral com essa build. */
  async chooseCore(c: CoreSet) {
    const first = this.buildOptions[0];
    const ids = first && c.combo.ids.join() === first.combo.ids.join() ? null : c.combo.ids;
    const vs = !!this.snap?.vsChampionId;
    if (this.snap) this.snap.coreChoice = ids;
    await api.setCore(ids);
    if (vs) this.chooseVs(null);
  }

  /** Onde o build vale: a lane ou, no ARAM, o modo. */
  place = (b: Build) => (b.aram ? t("mode.aram") : laneName(b.lane));

  setMode(mode: GameMode) {
    // Aparece logo (o backend confirma no snapshot); no navegador é só isso.
    if (this.snap) this.snap.mode = mode;
    return api.setMode(mode);
  }

  /** Buscando o build de um campeão (ainda sem nada dele na tela): o nome, no lugar do texto vazio. */
  pending = $derived(this.snap?.loading && !this.build && this.champ ? `${this.champ.name}…` : "");

  champName = (id: number) => this.assets?.champions[id]?.name ?? `#${id}`;

  /** A mesma busca da lupa (`champSearch`): acentos, nome interno, iniciais e apelidos. */
  findChampion(text: string): Champion | undefined {
    return findChampion(this.champions, text);
  }

  /** Carrega tudo e passa a ouvir o backend. Devolve a função que para de ouvir. */
  async init(): Promise<() => void> {
    // Ouve antes de ler: um snapshot que chega durante a carga não se perde e vale mais que a
    // resposta do `get_snapshot` (que pode ter sido montada antes dele).
    let live = false;
    const stop = await Promise.all([
      api.onSnapshot((s) => {
        live = true;
        this.applySnapshot(s);
      }),
      api.onCareer(() => void this.careerChanged()),
      // A barra de um widget de navegador mudou fixar, volume, lugar ou tamanho: só esses campos
      // (o resto pode estar sendo digitado no formulário).
      api.onWebWidgets((list) => {
        for (const w of list) {
          const c = this.settings?.overlay.webs.find((x) => x.id === w.id);
          if (c) Object.assign(c, { pinned: w.pinned, volume: w.volume, pos: w.pos, width: w.width, height: w.height });
        }
      }),
    ]);
    const unlisten = () => stop.forEach((f) => f());
    try {
      const [snap, settings, version, ownPages] = await Promise.all([
        api.snapshot(), api.settings(), api.version(), api.ownPages(),
      ]);
      if (!live) {
        if (snap.build && !snap.build.vs) this.lastGeneral = snap.build;
        this.snap = snap;
        this.followPhase(null, snap);
      }
      // Idioma antes de qualquer texto: a tela só aparece com as configurações carregadas.
      await setLocale(this.snap!.locale);
      this.version = version;
      this.ownPages = ownPages;
      this.savedLanguage = settings.language;
      this.settings = settings;
    } catch (e) {
      unlisten();
      throw e;
    }
    this.refreshAssets();
    this.refreshComposition();
    this.refreshInsights();
    this.loadHome();
    // Prévias do estúdio e navegador: ?dialogo=config|runas abre a janela por cima.
    if (query.get("dialogo") === "config") this.settingsOpen = true;
    if (query.get("dialogo") === "runas") this.openEditor(this.championPages[0]?.id ?? null);
    return unlisten;
  }

  private applySnapshot(s: Snapshot) {
    // Seleção nova: esquece a lane de confronto escolhida na anterior.
    if (s.phase === "ChampSelect" && this.snap?.phase !== "ChampSelect") this.vsLaneChoice = null;
    // Travou ou saiu da seleção: o erro da pré-seleção não diz mais nada.
    if (!s.canPick) this.pickError = null;
    // Idioma trocado (configuração ou cliente aberto em outro idioma): carrega e só então mostra.
    setLocale(s.locale);
    this.followPhase(this.snap, s);
    if (s.build && !s.build.vs) this.lastGeneral = s.build;
    this.snap = s;
    if (s.connected) this.refreshAssets();
    this.refreshComposition();
    this.refreshInsights();
  }

  /** Plano de jogo, seu plano e histórico contra os inimigos: só na seleção do Rift, quando mudam os campeões, o seu
   *  campeão, a sua posição, as opções ou os filtros do lolalytics (`insightRequest`). O plano busca um build geral
   *  por campeão (cache de 6 h); o seu plano e o histórico só leem as suas partidas guardadas. */
  refreshInsights() {
    const s = this.snap;
    const req = insightRequest({
      inChampSelect: !!s?.inChampSelect,
      mode: this.mode,
      allies: s?.allyPicks ?? [],
      enemies: s?.enemyPicks ?? [],
      championId: s?.championId,
      // A sua posição na seleção (a mesma das sugestões de pick e de ban).
      lane: s?.picks?.lane ?? s?.bans?.lane ?? null,
      settings: this.settings,
    });
    if (req.key === this.insightKey) return;
    this.insightKey = req.key;
    const mine = ++this.insightSeq;
    const fresh = () => mine === this.insightSeq;
    this.matchupsAsked = req.matchups;
    if (req.matchups) api.matchups(s!.enemyPicks).then((m) => { if (fresh()) this.matchups = m; }, () => { if (fresh()) this.matchups = []; });
    else this.matchups = [];
    if (req.own) api.historyPlan().then((p) => { if (fresh()) this.historyPlan = p; }, () => { if (fresh()) this.historyPlan = null; });
    else this.historyPlan = null;
    this.planError = false;
    if (!req.plan) {
      this.gamePlan = null;
      this.planBusy = false;
      return;
    }
    this.planBusy = true;
    api.gamePlan().then(
      (p) => { if (fresh()) this.gamePlan = p; },
      () => { if (fresh()) { this.gamePlan = null; this.planError = true; } },
    ).finally(() => { if (fresh()) this.planBusy = false; });
  }

  /** Dados do cliente (ou a cópia da última conexão): um pedido por vez; sem eles, tenta de novo na próxima conexão. */
  refreshAssets() {
    if (this.assets || this.assetsLoad) return;
    this.assetsLoad = api.assets()
      .then((a) => {
        this.assets = a;
        if (a && !mocked) warmIcons(a);
      }, () => {})
      .finally(() => (this.assetsLoad = null));
  }

  /** Composição de dano (tipo de dano pelo cliente) quando mudam os campeões ou o build em tela. */
  refreshComposition() {
    const s = this.snap;
    const allies = s?.allyPicks ?? [];
    const enemies = s?.enemyPicks ?? [];
    const b = s?.build;
    const key = JSON.stringify([allies, enemies, b?.slug, b?.lane, b?.vs?.championId, b?.n, this.minGames]);
    if (key === this.compKey) return;
    this.compKey = key;
    const mine = ++this.compSeq;
    if (!allies.length && !enemies.length) {
      this.composition = null;
      return;
    }
    api.composition(allies, enemies).then(
      (c) => { if (mine === this.compSeq) this.composition = c; },
      () => { if (mine === this.compSeq) this.composition = null; },
    );
  }

  // ----- tela inicial e análise da partida -----

  /** Elo, histórico e a comparação da fila (o que estava na tela fica até chegar o novo). */
  async loadHome() {
    this.home = await api.home().catch(() => this.home);
    if (this.screen === "home") this.loadCompare();
    this.loadProgress();
  }

  async loadProgress() {
    try {
      this.progress = await api.progress();
      this.progressError = null;
    } catch (e) {
      this.progressError = String(e);
    }
  }

  /** Tela de progresso: foco, pilares, conquistas e recordes. */
  openProgress() {
    this.screen = "progress";
    this.loadProgress();
  }

  async setFocus(pillars: Pillar[]) {
    try {
      this.progress = await api.setFocus(pillars);
      this.progressError = null;
    } catch (e) {
      this.progressError = String(e);
    }
  }

  async loadCompare() {
    const mine = ++this.compareSeq;
    if (!this.home) return;
    this.compareBusy = true;
    try {
      const c = await api.compare(this.ladder);
      if (mine !== this.compareSeq) return;
      this.compare = c;
      this.compareError = null;
    } catch (e) {
      if (mine !== this.compareSeq) return;
      this.compare = null;
      this.compareError = String(e);
    } finally {
      if (mine === this.compareSeq) this.compareBusy = false;
    }
  }

  setLadder(l: Ladder) {
    if (l === this.ladder) return;
    this.ladder = l;
    this.compare = null;
    this.loadCompare();
  }

  goHome() {
    this.screen = "home";
    this.loadHome();
  }

  /** Tela do elo: a temporada inteira e as passadas, na fila escolhida na inicial. */
  openRank() {
    this.screen = "rank";
  }

  /** Abre a tier list: na primeira vez, na lane que você mais joga (numa sala de ARAM, no ARAM). */
  openTiers() {
    this.screen = "tiers";
    if (!this.tierLane) {
      const count = new Map<string, number>();
      for (const g of this.home?.games.slice(0, 20) ?? []) if (g.lane) count.set(g.lane, (count.get(g.lane) ?? 0) + 1);
      const usual = [...count].sort((a, b) => b[1] - a[1])[0]?.[0] ?? "top";
      this.tierLane = this.aram ? "aram" : (this.snap?.inChampSelect && this.snap.picks?.lane) || usual;
    }
    this.refreshTiers();
  }

  setTierLane(lane: string) {
    if (lane === this.tierLane) return;
    this.tierLane = lane;
    this.tierList = null;
    this.tierScroll = 0;
    this.refreshTiers();
  }

  setTierElo(tier: string) {
    this.tierChoice = tier === this.settings?.tier ? "" : tier;
    this.tierScroll = 0;
    this.refreshTiers();
  }

  /** Busca a tier list se a da tela é de outro filtro, falhou ou tem mais de uma hora. */
  refreshTiers() {
    const s = this.settings;
    const key = [this.tierLane, this.tierLane === "aram" ? "" : this.tierElo, s?.region, s?.patch].join();
    if (key === this.tierKey && (this.tierBusy || (this.tierList && Date.now() - this.tierAt < 3_600_000))) return;
    this.tierKey = key;
    this.loadTiers();
  }

  private async loadTiers() {
    const mine = ++this.tierSeq;
    this.tierBusy = true;
    this.tierError = null;
    try {
      const list = await api.tierList(this.tierLane === "aram" ? null : this.tierLane, this.tierElo);
      if (mine !== this.tierSeq) return;
      this.tierList = list;
      this.tierAt = Date.now();
    } catch (e) {
      if (mine !== this.tierSeq) return;
      this.tierList = null;
      this.tierError = String(e);
    } finally {
      if (mine === this.tierSeq) this.tierBusy = false;
    }
  }

  /** Build de um campeão da tier list em tela. */
  openBuild(championId: number) {
    const list = this.tierList;
    if (!list) return;
    this.screen = "live";
    return api.openBuild(championId, list.lane || null, list.aram);
  }

  openMatch(id: number) {
    if (id !== this.matchId) this.review = null;
    this.matchId = id;
    this.screen = "match";
    this.loadReview();
  }

  /** Troca o elo da comparação (vale para as próximas partidas abertas também). */
  setReviewTier(tier: string | null) {
    this.reviewTier = tier;
    this.loadReview();
  }

  private async loadReview() {
    const mine = ++this.reviewSeq;
    this.reviewError = null;
    this.reviewLoading = true;
    try {
      const r = await api.review(this.matchId, this.reviewTier);
      if (mine === this.reviewSeq) this.review = r;
    } catch (e) {
      // Uma nova tentativa que falha não apaga a análise que já está na tela.
      if (mine === this.reviewSeq && !this.review) this.reviewError = String(e);
    } finally {
      if (mine === this.reviewSeq) this.reviewLoading = false;
    }
  }

  /** O backend gravou algo no perfil (elo, partida nova, PDL ou o detalhe de uma partida). */
  private async careerChanged() {
    await this.loadHome();
    const lp = this.home?.games.find((g) => g.id === this.matchId)?.lp ?? null;
    if (this.screen === "match" && (this.review ? !!lp && !this.review.lp : !!this.reviewError)) this.loadReview();
  }

  /** Fase nova: a seleção vai para o build; a partida que terminou, para a análise. */
  private followPhase(before: Snapshot | null, now: Snapshot) {
    if (!before && query.get("tela") === "tiers") this.openTiers();
    if (!before && query.get("tela") === "progresso") this.openProgress();
    if (!before && query.get("tela") === "elo") {
      this.openRank();
      if (query.get("fila") === "flex") this.ladder = "flex";
    }
    if (now.inChampSelect && !before?.inChampSelect) this.screen = "live";
    // Olhando outra tela na seleção: a sua vez de banir e o campeão travado trazem de volta.
    else if (now.inChampSelect && ((now.canBan && !before?.canBan) || (now.locked && !before?.locked))) this.screen = "live";
    else if (now.postGame && now.postGame !== before?.postGame) {
      // Janela reaberta muito depois (já fora da tela de fim): fica na inicial.
      if (before || ["WaitingForStats", "PreEndOfGame", "EndOfGame"].includes(now.phase)) this.openMatch(now.postGame);
    }
  }

  lookup(championId: number, lane: string | null) {
    this.screen = "live";
    return api.lookup(championId, lane);
  }

  /** Busca pelo nome digitado; devolve true se achou. */
  search(text: string): boolean {
    const c = this.findChampion(text);
    if (c) this.lookup(c.id, null);
    return !!c;
  }

  changeLane(lane: string) {
    if (this.snap?.championId) api.lookup(this.snap.championId, lane);
  }

  chooseVs(id: number | null) {
    if (id === null) this.vsLaneChoice = null;
    api.setVs(id, id === null ? null : this.vsLane);
  }

  changeVsLane(lane: string) {
    this.vsLaneChoice = lane;
    if (this.snap?.vsChampionId) api.setVs(this.snap.vsChampionId, lane);
  }

  async importNow() {
    // O botão já fica desabilitado; isto segura um segundo clique antes de a tela atualizar.
    if (this.importing) return;
    this.importing = true;
    this.importError = null;
    try {
      await api.reimport();
    } catch (e) {
      this.importError = String(e);
    } finally {
      this.importing = false;
    }
  }

  /** Roda `f` depois das gravações anteriores (configurações e páginas próprias): o backend recebe
   *  na ordem dos cliques e a última mudança é a que fica. */
  private enqueue<T>(f: () => Promise<T>): Promise<T> {
    const run = this.queue.then(f);
    this.queue = run.catch(() => {});
    return run;
  }

  /** Grava as configurações (na fila, com o estado da hora em que sai). */
  save(): Promise<void> {
    return this.enqueue(async () => {
      if (!this.settings) return;
      await api.saveSettings($state.snapshot(this.settings));
      // Elo, região ou período novos com a tier list aberta.
      if (this.screen === "tiers") this.refreshTiers();
      // Plano e histórico ligados/desligados (ou filtros novos) na seleção.
      this.refreshInsights();
      // Idioma trocado: o backend também manda o locale novo no snapshot; lendo aqui, a troca
      // aparece logo (e no navegador, onde não há evento).
      if (this.settings.language === this.savedLanguage) return;
      this.savedLanguage = this.settings.language;
      await setLocale((await api.snapshot()).locale);
    });
  }

  /** Mais jogada / Maior WR / uma página sua. A troca já aparece; o backend grava e leva para o cliente. */
  async chooseRunes(choice: RuneChoice) {
    if (!this.settings || choice === this.runeTab) return;
    const ownId = choice.startsWith("own:") ? Number(choice.slice(4)) : null;
    for (const p of this.championPages) p.active = p.id === ownId;
    if (choice === "pick" || choice === "win") this.settings.runeChoice = choice;
    await this.ownCall(() => api.chooseRunes(ownId === null ? (choice as "pick" | "win") : "own", ownId));
  }

  /** Clique numa sugestão de ban na sua vez: bane no cliente (marca e trava). */
  async ban(championId: number, sure = false) {
    if (!this.snap?.canBan || this.banBusy !== null) return;
    if (theme.confirmActions && !sure) {
      this.ask = { text: t("themes.confirmBan", { name: this.champName(championId) }), run: () => this.ban(championId, true) };
      return;
    }
    this.banBusy = championId;
    this.banError = null;
    try {
      await api.banChampion(championId);
      // O cliente confirma pelo WebSocket; até lá, nada de segundo clique.
      if (this.snap) this.snap.canBan = false;
    } catch (e) {
      this.banError = t("app.banFailed", { error: String(e) });
    } finally {
      this.banBusy = null;
    }
  }

  /** Clique numa sugestão de pick: mostra o build e, se você ainda não travou, marca o campeão no
   *  cliente. Nunca trava. */
  async pick(championId: number, lane: string | null, sure = false) {
    if (theme.confirmActions && this.snap?.canPick && !sure) {
      this.ask = { text: t("themes.confirmPick", { name: this.champName(championId) }), run: () => this.pick(championId, lane, true) };
      return;
    }
    const mine = ++this.pickSeq;
    this.pickError = null;
    await this.lookup(championId, lane);
    if (!this.snap?.canPick) return;
    try {
      await api.pickChampion(championId);
      // O cliente confirma pelo WebSocket; o destaque já aparece (vale o último clique).
      if (mine === this.pickSeq && this.snap) this.snap.myChampion = championId;
    } catch (e) {
      if (mine === this.pickSeq) this.pickError = t("app.pickFailed", { error: String(e) });
    }
  }

  /** A opção mora no jogo: só com o cliente aberto e fora da partida (o jogo regrava ao sair). */
  canSetTimers = $derived(
    !!this.snap?.connected && !this.timersBusy && !["GameStart", "InProgress", "Reconnect"].includes(this.snap.phase),
  );

  /** Timers da selva do próprio jogo. A caixa mostra sempre o valor em uso, que volta no snapshot. */
  async setJungleTimers(on: boolean) {
    if (!this.canSetTimers) return;
    this.timersBusy = true;
    this.timersError = null;
    try {
      await api.setJungleTimers(on);
      if (this.snap) this.snap.jungleTimers = on;
    } catch (e) {
      this.timersError = String(e);
    } finally {
      this.timersBusy = false;
    }
  }

  /** Copia a página atual do cliente como página nova do campeão em tela (com o nome dela no cliente). */
  async copyFromClient() {
    const id = this.snap?.championId;
    if (id) await this.ownCall(() => api.saveOwnRunes(id, null, null));
  }

  openEditor(pageId: number | null) {
    this.ownError = null;
    this.editor = { pageId };
  }

  /** Salva a página montada no editor para o campeão em tela; devolve se deu certo. */
  async saveOwnRunesPage(pageId: number | null, name: string, primaryStyle: number, subStyle: number, perks: number[]): Promise<boolean> {
    const id = this.snap?.championId;
    if (!id) return false;
    await this.ownCall(() => api.saveOwnRunesPage(id, pageId, name, primaryStyle, subStyle, perks));
    return !this.ownError;
  }

  async deleteOwnRunes(championId: number, pageId: number) {
    await this.ownCall(() => api.deleteOwnRunes(championId, pageId));
  }

  /** Comando das páginas próprias, na fila; a lista (e o erro) que vale é a da última chamada. */
  private async ownCall(f: () => Promise<OwnPage[]>) {
    const mine = ++this.ownSeq;
    const last = () => mine === this.ownSeq;
    this.ownBusy = true;
    this.ownError = null;
    try {
      const pages = await this.enqueue(f);
      if (last()) this.ownPages = pages;
    } catch (e) {
      if (!last()) return;
      this.ownError = String(e);
      // Volta ao que o backend tem (a troca otimista pode ter falhado).
      const [pages, settings] = await Promise.all([api.ownPages().catch(() => null), api.settings().catch(() => null)]);
      if (!last()) return;
      if (pages) this.ownPages = pages;
      if (settings) this.settings = settings;
    } finally {
      if (last()) this.ownBusy = false;
    }
  }

  /** WPA ↔ WR: grava e o backend recalcula bans e picks (com o cache, sem requisição nova). */
  setMetric(m: Metric) {
    if (!this.settings || this.settings.metric === m) return;
    this.settings.metric = m;
    this.save();
  }

  async checkUpdateNow() {
    // Dois cliques seguidos: vale a resposta da última consulta.
    const mine = ++this.updateSeq;
    const show = (text: string) => void (mine === this.updateSeq && (this.updateCheck = text));
    show(t("app.updateChecking"));
    try {
      // Procurar à mão mostra o aviso de novo, mesmo se você clicou em "Depois".
      try { localStorage.removeItem(UPDATE_SNOOZE_KEY); } catch { /* sem armazenamento */ }
      const u = await api.checkUpdate();
      show(u ? t("app.updateFound", { version: u.version }) : t("app.updateNone"));
    } catch (e) {
      show(String(e));
    }
  }
}

export const app = new AppState();

// Só em desenvolvimento: `__app` no console do navegador para inspecionar o estado.
if (import.meta.env.DEV) (globalThis as Record<string, unknown>).__app = app;
