//! Overlay na partida: janela transparente, sempre por cima, que deixa o clique passar, do tamanho
//! da área de desenho do jogo. Lê só a API da partida (`live.rs`, GET em 127.0.0.1:2999) e o
//! `game.cfg` (`hud.rs`); nunca toca no processo do jogo. A tecla do placar é lida com
//! `GetAsyncKeyState` (só leitura; nunca mandamos tecla).
//!
//! Recursos (cada um ligável em `OverlaySettings`): timer de volta dos inibidores no minimapa,
//! próximo item do build importado quando o ouro dá, CS por minuto, diferença de ouro em itens por
//! rota e gráfico do ouro em itens (os dois com a tecla do placar segurada), e o timer dos feitiços
//! inimigos marcado com Alt+clique no placar (`enemy_spells.rs`; mouse e teclado só de leitura).
//! Com a tecla do placar segurada, a janela aceita o mouse em cima das janelinhas (`grabs_mouse`):
//! dá para arrastar e mudar o tamanho como no modo de ajuste; fora delas o clique continua passando.
//!
//! As contas ficam aqui (testáveis); a janela (`src/lib/overlay/`) só desenha o `Frame`.

use crate::app::Shared;
use crate::assets::Assets;
use crate::enemy_spells::{self, Slot, Timer};
use crate::fit::{Profile, Style};
use crate::hud::{self, HudConfig, Rect};
use crate::live::{self, Game, Player, Team};
use crate::lola::averages::{self, Reference};
use crate::mayhem::Cards;
use crate::mode::MAYHEM_GAME_MODE;
use crate::scout::{self, Scouting};
use crate::settings::OverlaySettings;
use crate::versus;
use crate::waves;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant, SystemTime};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

pub const LABEL: &str = "overlay";
/// O inibidor volta 5 min depois de destruído.
pub const INHIB_RESPAWN: f64 = 300.0;
/// O dragão volta 5 min depois de abatido; o Ancião e o Barão, 6 min.
pub const DRAGON_RESPAWN: f64 = 300.0;
pub const ELDER_RESPAWN: f64 = 360.0;
pub const BARON_RESPAWN: f64 = 360.0;
/// Destaque do objetivo no último minuto antes de voltar.
pub const OBJECTIVE_WARN: f64 = 60.0;
/// Sem berloque depois de 1:30 de jogo: aviso.
const TRINKET_GRACE: f64 = 90.0;
/// Lado do Summoner's Rift no minimapa (`mCustomMinimapBackgrounds.mSize` do `map11.bin`).
const MAP_SIZE: f64 = 14850.0;
/// Mapa do Summoner's Rift na API da partida (`mapNumber`).
const RIFT_MAP: i64 = 11;
/// `gameMode` das partidas normais e ranqueadas do Rift.
const RIFT_GAME_MODE: &str = "CLASSIC";
/// Mapa do ARAM na API da partida (`mapNumber`).
const ARAM_MAP: i64 = 12;
/// Voltas do laço (≈ segundos) até pedir de novo as cartas ou as médias que não vieram.
const RETRY: u32 = 60;
/// Um ponto do gráfico a cada 10 s de jogo.
const GRAPH_STEP: f64 = 10.0;
const POSITIONS: [&str; 5] = ["TOP", "JUNGLE", "MIDDLE", "BOTTOM", "UTILITY"];

/// Estado do overlay entre as voltas do laço (fora do `Shared` para não misturar com a seleção).
#[derive(Default)]
pub struct OverlayState {
    /// Um laço da partida rodando (no máximo um: `run` é chamado em `GameStart` e de novo em
    /// `InProgress`/`Reconnect`).
    running: AtomicBool,
    /// Muda a cada partida que o laço acompanha: a thread da tecla do placar sai quando o número
    /// dela deixa de ser o atual (fim da partida ou laço recomeçado).
    session: AtomicU32,
    /// Modo de ajuste: a janela aceita clique e as janelinhas se arrastam.
    edit: AtomicBool,
    tab: AtomicBool,
    /// Tecla do placar (código virtual).
    key: AtomicU32,
    /// Jogo em primeiro plano (o overlay some quando você troca de janela).
    foreground: AtomicBool,
    /// Seu campeão (alias do cliente) e a ordem de compra do build importado.
    me: Mutex<Me>,
    history: Mutex<GoldHistory>,
    /// O que a leitura das cartas oferecidas usa; `None` = parada (modo, configuração, Alt+Tab).
    scan: Mutex<Option<Scan>>,
    /// Feitiços inimigos clicáveis no placar; `None` = desligado, fora do Rift ou no modo de ajuste.
    board: Mutex<Option<Board>>,
    /// Contagens dos feitiços inimigos. Trava sempre depois da `board`.
    spells: Mutex<Vec<Timer>>,
    /// Scout dos dois times desta partida (`scout.rs`).
    scout: Mutex<Scouting>,
    /// Médias do seu campeão na sua rota no outro elo, e de quem elas são.
    versus: Mutex<Option<(VersusKey, Reference)>>,
    /// Janelinhas que se arrastam com a tecla do placar segurada (a janela manda, `overlay_grab`).
    grab: Mutex<Grab>,
}

/// Caixa de uma janelinha em pixels físicos, a partir do canto da janela do overlay.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
pub struct HitBox {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// O que decide se o overlay aceita o mouse com a tecla do placar segurada.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Grab {
    /// Caixas das janelinhas na tela agora.
    pub boxes: Vec<HitBox>,
    /// Uma janelinha está sendo arrastada (ou mudando de tamanho): o cursor pode sair da caixa.
    pub dragging: bool,
    /// Canto da janela do overlay (= da área do jogo) na tela.
    pub origin: (i32, i32),
}

/// Com a tecla do placar segurada (fora do modo de ajuste, que já aceita o mouse na janela toda),
/// o overlay aceita o mouse só com o cursor em cima de uma janelinha, ou enquanto arrasta uma. Fora
/// delas o clique continua indo para o jogo (inclusive o Alt+clique dos feitiços).
pub fn grabs_mouse(tab: bool, edit: bool, cursor: Option<(i32, i32)>, grab: &Grab) -> bool {
    if edit || !tab {
        return false;
    }
    if grab.dragging {
        return true;
    }
    let Some((cx, cy)) = cursor else {
        return false;
    };
    let (x, y) = (f64::from(cx - grab.origin.0), f64::from(cy - grab.origin.1));
    grab.boxes
        .iter()
        .any(|b| x >= b.x && x < b.x + b.w && y >= b.y && y < b.y + b.h)
}

/// Janela do overlay (0 = nenhuma): conta como o jogo em primeiro plano, se um clique nela a ativar.
static OVERLAY_HWND: AtomicIsize = AtomicIsize::new(0);

pub fn is_overlay(hwnd: isize) -> bool {
    hwnd != 0 && OVERLAY_HWND.load(Ordering::Relaxed) == hwnd
}

/// De quem são as médias da comparação ao vivo: campeão, lane e elo da configuração.
#[derive(Debug, Clone, PartialEq)]
struct VersusKey {
    alias: String,
    lane: &'static str,
    tier: String,
}

/// O placar no último quadro, para o Alt+clique.
struct Board {
    rect: GameRect,
    slots: Vec<Slot>,
    /// Relógio do jogo no quadro e quando ele foi lido (o laço é de 1 s).
    time: f64,
    at: Instant,
    copy: bool,
}

impl Board {
    fn now(&self) -> f64 {
        self.time + self.at.elapsed().as_secs_f64()
    }
}

/// Área do jogo na tela e a ordem das cartas para o seu campeão.
#[derive(Clone)]
struct Scan {
    rect: GameRect,
    cards: Arc<Cards>,
}

#[derive(Debug, Default)]
pub struct Me {
    pub alias: Option<String>,
    pub path: Vec<i64>,
    /// Ordem de compra da "Outra build" do conjunto de itens (vazia = só a `path`): o lembrete
    /// passa para ela quando você compra mais itens dela que da escolhida (`active_path`).
    pub alt_path: Vec<i64>,
    /// Ordem de habilidades do build importado ("QWEQQRQEQEREEWW"; a 1ª letra é o nível 1).
    pub skills: String,
    /// Cartas do ARAM: Desordem e o campeão (alias) delas.
    pub cards: Option<(String, Arc<Cards>)>,
    /// Perfil da build (arredondado) com que as cartas foram ordenadas.
    pub cards_build: Option<[u8; 7]>,
    /// Estilo de build escolhido na janela (no lugar da build importada).
    pub style: Option<Style>,
    /// Ordem de compra do build em tela, para as cartas quando ele não foi importado.
    pub shown_path: Vec<i64>,
    /// Seu lado na partida (do `lineup.rs`, pelo seu PUUID na sessão do gameflow): desempata
    /// quando os dois times têm o seu campeão.
    pub side: Option<Team>,
}

impl Me {
    /// Esquece o build, as cartas e o estilo (campeão ou seleção nova).
    fn forget_build(&mut self) {
        self.path.clear();
        self.alt_path.clear();
        self.skills.clear();
        self.shown_path.clear();
        self.cards = None;
        self.cards_build = None;
        self.style = None;
    }
    /// A ordem que o lembrete segue: a da build escolhida, ou a da outra build do conjunto de
    /// itens se na mochila há mais itens só dela que só da escolhida (empate fica na escolhida).
    /// O jogo não diz qual conjunto está aberto na loja: o que você comprou é o que diz.
    pub fn active_path(&self, me: &Player, assets: &Assets) -> &[i64] {
        if self.alt_path.is_empty() {
            return &self.path;
        }
        let roots: Vec<i64> = me
            .items
            .iter()
            .map(|(id, _)| assets.item_root(*id))
            .collect();
        let only = |a: &[i64], b: &[i64]| {
            a.iter()
                .map(|id| assets.item_root(*id))
                .filter(|r| roots.contains(r) && !b.iter().any(|x| assets.item_root(*x) == *r))
                .count()
        };
        if only(&self.alt_path, &self.path) > only(&self.path, &self.alt_path) {
            &self.alt_path
        } else {
            &self.path
        }
    }

    /// Você na partida (`find_me`).
    fn find<'a>(&self, game: &'a Game) -> Option<&'a Player> {
        find_me(game, self.alias.as_deref(), self.side)
    }

    /// A build planejada: o estilo escolhido na janela, senão a importada.
    fn plan(&self, assets: &Assets) -> Option<Profile> {
        match self.style {
            Some(s) => Some(Profile::of_style(s)),
            None => Profile::of_path(&self.path, assets)
                .or_else(|| Profile::of_path(&self.shown_path, assets)),
        }
    }

    /// As cartas do campeão `alias`, se são as dele.
    fn cards_of(&self, alias: &str) -> Option<&Arc<Cards>> {
        self.cards
            .as_ref()
            .filter(|(a, _)| a.eq_ignore_ascii_case(alias))
            .map(|(_, c)| c)
    }
}

/// Trava sem se importar com envenenamento (os dados continuam válidos: só números e textos).
fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl OverlayState {
    /// Campeão travado na seleção (chamado pelo `app.rs`). Outro campeão: a ordem de compra
    /// guardada era do anterior (de outra partida ou de uma troca) e deixa de valer.
    pub fn set_champion(&self, alias: Option<String>) {
        let Some(alias) = alias else {
            return;
        };
        let mut me = lock(&self.me);
        if me.alias.as_deref() != Some(alias.as_str()) {
            me.alias = Some(alias);
            me.forget_build();
        }
    }
    /// Seu lado na partida (`None` = partida nova, ainda sem a sessão lida).
    pub fn set_side(&self, side: Option<Team>) {
        lock(&self.me).side = side;
    }
    /// Estilo de build escolhido na janela (só vale para o seu campeão).
    pub fn set_style(&self, alias: &str, style: Option<Style>) {
        let mut me = lock(&self.me);
        if me.alias.as_deref() == Some(alias) {
            me.style = style;
        }
    }
    /// Cartas do campeão (só valem se ele ainda é o seu: olhar outro na janela não troca).
    pub fn set_cards(&self, alias: &str, cards: Arc<Cards>) {
        let mut me = lock(&self.me);
        if me.alias.as_deref() == Some(alias) {
            me.cards = Some((alias.to_string(), cards));
            // Na partida, a ordem é refeita com os itens comprados.
            me.cards_build = None;
        }
    }
    /// Ordem de compra do build em tela (só vale para o seu campeão).
    pub fn set_shown_path(&self, alias: &str, path: Vec<i64>) {
        let mut me = lock(&self.me);
        if me.alias.as_deref() == Some(alias) {
            me.shown_path = path;
        }
    }
    /// Cartas do campeão que está na partida (achado pela API): o app não viu a seleção ou a troca.
    fn set_game_cards(&self, alias: &str, cards: Arc<Cards>, build: Option<[u8; 7]>) {
        let mut me = lock(&self.me);
        me.cards = Some((alias.to_string(), cards));
        me.cards_build = build;
    }
    /// Seleção nova: as cartas e as ordens de compra eram da partida anterior (o modo pode ser
    /// outro), mesmo que o campeão se repita. A importação e a busca desta seleção preenchem de novo.
    /// O campeão também sai: se o app não vir a escolha desta seleção, um inimigo com o seu campeão
    /// da partida anterior passaria por você; sem ele, você é achado pelas suas habilidades
    /// (`find_me`). Reconectar à mesma partida não passa pela seleção e mantém o campeão.
    pub fn new_selection(&self) {
        let mut me = lock(&self.me);
        me.forget_build();
        me.alias = None;
    }
    /// Ordem de habilidades do build importado (chamado em toda importação, antes da ordem de compra).
    pub fn set_skills(&self, alias: Option<String>, skills: String) {
        let mut me = lock(&self.me);
        if alias.is_some() && me.alias != alias {
            me.alias = alias;
            me.path.clear();
            me.alt_path.clear();
            me.shown_path.clear();
            me.cards = None;
            me.cards_build = None;
            me.style = None;
        }
        me.skills = skills;
    }
    /// Ordens de compra das duas builds do conjunto importado (chamado na importação dos itens).
    pub fn set_path(&self, alias: Option<String>, path: Vec<i64>, alt: Vec<i64>) {
        let mut me = lock(&self.me);
        if alias.is_some() && me.alias != alias {
            me.alias = alias;
            me.skills.clear();
            me.shown_path.clear();
            me.cards = None;
            me.cards_build = None;
            me.style = None;
        }
        me.path = path;
        me.alt_path = alt;
    }
    /// Build escolhida na janela durante a partida (só vale para o seu campeão): o lembrete segue
    /// ela, sem trocar sozinho pela mochila.
    pub fn choose_path(&self, alias: &str, path: Vec<i64>) {
        let mut me = lock(&self.me);
        if me.alias.as_deref() == Some(alias) {
            me.path = path;
            me.alt_path.clear();
        }
    }
    pub fn editing(&self) -> bool {
        self.edit.load(Ordering::Relaxed)
    }

    /// Caixas das janelinhas que a janela mostra agora e se uma está sendo arrastada.
    pub fn set_grab(&self, boxes: Vec<HitBox>, dragging: bool) {
        let mut g = lock(&self.grab);
        g.boxes = boxes;
        g.dragging = dragging;
    }
    /// Alt+clique no ponto (x, y) da tela: marca ou cancela o feitiço que está ali. Devolve as
    /// contagens de agora e o texto para copiar, ou `None` se não havia feitiço no ponto.
    fn mark_spell(&self, x: i32, y: i32) -> Option<(Vec<enemy_spells::View>, Option<String>)> {
        let board = lock(&self.board);
        let b = board.as_ref()?;
        let (gx, gy) = (f64::from(x - b.rect.x), f64::from(y - b.rect.y));
        let slot = enemy_spells::hit(&b.slots, gx, gy)?;
        let now = b.now();
        let mut timers = lock(&self.spells);
        let ready = enemy_spells::toggle(&mut timers, slot, now);
        let text = ready
            .filter(|_| b.copy)
            .map(|at| enemy_spells::chat_text(slot, at));
        Some((enemy_spells::views(&timers, &b.slots, now), text))
    }
    /// Diagnóstico no terminal: o que o app viu de um clique com o placar aberto ou com o Alt.
    fn click_note(&self, (x, y): (i32, i32), tab: bool, alt: bool) -> Option<String> {
        let board = lock(&self.board);
        let b = board.as_ref()?;
        let (gx, gy) = (f64::from(x - b.rect.x), f64::from(y - b.rect.y));
        let near = b
            .slots
            .iter()
            .map(|s| {
                let (dx, dy) = (
                    gx - (s.icon.x + s.icon.w / 2.0),
                    gy - (s.icon.y + s.icon.h / 2.0),
                );
                (dx.hypot(dy), dx, dy, s)
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map_or("nenhum".into(), |(_, dx, dy, s)| {
                let hit = if enemy_spells::hit(&b.slots, gx, gy).is_some() {
                    "DENTRO"
                } else {
                    "fora"
                };
                format!(
                    "{} {} a ({dx:.0}, {dy:.0}) px do centro, {hit}",
                    s.alias, s.spell
                )
            });
        Some(format!(
            "clique em ({gx:.0}, {gy:.0}), placar {tab}, Alt {alt}; {} ícones; mais perto: {near}",
            b.slots.len()
        ))
    }
    /// Sem placar para clicar (as contagens em andamento continuam).
    fn clear_board(&self) {
        *lock(&self.board) = None;
    }
    /// Placar do quadro de agora e as contagens que ainda valem.
    fn set_board(&self, b: Board) -> Vec<enemy_spells::View> {
        let mut board = lock(&self.board);
        let mut timers = lock(&self.spells);
        enemy_spells::prune(&mut timers, b.time);
        let views = enemy_spells::views(&timers, &b.slots, b.time);
        *board = Some(b);
        views
    }
}

// ---------------------------------------------------------------- contas (sem janela)

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct InhibTimer {
    pub x: f64,
    pub y: f64,
    /// Segundos até voltar.
    pub seconds: f64,
    /// Inibidor do seu time.
    pub ally: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NextItem {
    /// Próximo item do build.
    pub id: i64,
    /// Ouro que falta para o que aparece: o item, ou o componente (`part`) quando o item todo
    /// ainda não dá (componentes que você tem já descontados).
    pub cost: u32,
    /// Componente do item que o ouro já compra (o mais caro), quando o item todo não dá.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<i64>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Cs {
    pub total: u32,
    pub per_min: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LaneDiff {
    /// Centro entre as duas colunas do placar, na altura da linha.
    pub x: f64,
    pub y: f64,
    /// Diferença (sempre positiva).
    pub gold: u32,
    /// O seu lado (coluna da esquerda) está na frente.
    pub ally_ahead: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NextSkill {
    /// "Q", "W", "E" ou "R".
    pub key: String,
    /// Prioridade do build para maximizar as básicas ("Q", "E", "W").
    pub order: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ObjectiveTimer {
    /// "dragon", "elder", "dragonOrElder" (não dá para saber se um time já tem a alma), "baron";
    /// "grubs" e "herald" (nascimento, `waves::spawns`); "cannon" (próxima onda com canhão).
    pub kind: String,
    /// Segundos até voltar.
    pub seconds: f64,
    /// Último minuto.
    pub soon: bool,
}

/// Você menos o inimigo da sua posição (o que o placar mostra).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Opponent {
    /// Alias do campeão inimigo (para o ícone).
    pub alias: String,
    pub cs: i64,
    pub level: i64,
    /// Ouro em itens.
    pub gold: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub kills: u32,
    pub deaths: u32,
    pub assists: u32,
    /// (abates + assistências) / mortes (mortes 0 contam como 1).
    pub kda: f64,
    /// Participação em abates (0..1); `None` enquanto o seu time não matou ninguém.
    pub kill_share: Option<f64>,
    /// Placar de visão por minuto.
    pub vision_per_min: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Graph {
    /// Sempre do mesmo tamanho (embaixo do placar).
    pub rect: Rect,
    /// `(segundos, seu time − inimigo)` em ouro de itens.
    pub points: Vec<(f64, f64)>,
}

/// Tudo o que a janela desenha, em pixels físicos da área de desenho do jogo.
#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Frame {
    /// Dados de exemplo (modo de ajuste sem partida).
    pub preview: bool,
    pub edit: bool,
    pub visible: bool,
    pub tab: bool,
    pub width: f64,
    pub height: f64,
    /// Escala do HUD (para o tamanho das janelinhas acompanhar o do jogo).
    pub scale: f64,
    pub game_time: f64,
    pub minimap: Option<Rect>,
    pub scoreboard: Option<Rect>,
    pub inhibitors: Vec<InhibTimer>,
    pub next_item: Option<NextItem>,
    /// Próxima habilidade a subir (com ponto sobrando).
    pub next_skill: Option<NextSkill>,
    /// Volta do dragão e do Barão depois de abatidos, nascimento das Vastilarvas e do Arauto e a
    /// próxima onda com canhão (cada um com a sua opção).
    pub objectives: Vec<ObjectiveTimer>,
    /// Itens contra a composição inimiga (`counter.rs`).
    pub counters: Vec<crate::counter::Counter>,
    pub cs: Option<Cs>,
    /// Você contra o inimigo da sua posição.
    pub opponent: Option<Opponent>,
    /// Seus KDA, participação em abates e visão por minuto.
    pub stats: Option<Stats>,
    /// Você está sem berloque.
    pub no_trinket: bool,
    /// Você contra a média de outro elo, agora.
    pub versus: Option<versus::View>,
    pub lanes: Vec<LaneDiff>,
    pub graph: Option<Graph>,
    /// Cartas do ARAM: Desordem (a janela mostra com a tecla do placar).
    pub cards: Option<Arc<Cards>>,
    /// Feitiços inimigos que você marcou.
    pub spells: Vec<enemy_spells::View>,
    /// Scout dos dois times (a janela mostra no carregamento e com a tecla do placar).
    pub scout: Option<scout::View>,
    /// Tela de carregamento: a API da partida ainda não responde.
    pub loading: bool,
    /// Meta do foco agora e o aviso da vez (`progress.rs`; só números seus).
    pub goal: Option<crate::progress::LiveGoal>,
    pub toast: Option<crate::progress::LiveToast>,
    pub settings: OverlaySettings,
}

/// Inibidor do evento → (time, rota: L = topo, C = meio, R = robô). Dois formatos:
/// - o atual, conferido em partidas em 2026-11-27: "Inhib_TChaos_L1_P1_1931666598_0" (time por
///   extenso; rota numerada de baixo para cima: `L0` = robô, `L1` = meio, `L2` = topo; o resto
///   é a posição na rota e um id fixo da estrutura);
/// - o antigo, das referências da comunidade: "Barracks_T1_L1" (T1 = azul, letra da rota).
pub(crate) fn parse_barracks(s: &str) -> Option<(Team, char)> {
    if let Some(rest) = s.strip_prefix("Inhib_T") {
        let mut parts = rest.split('_');
        let team = match parts.next()? {
            "Order" => Team::Order,
            "Chaos" => Team::Chaos,
            _ => return None,
        };
        let lane = match parts.next()? {
            "L0" => 'R',
            "L1" => 'C',
            "L2" => 'L',
            _ => return None,
        };
        return Some((team, lane));
    }
    let rest = s.strip_prefix("Barracks_T")?;
    let mut c = rest.chars();
    let team = match c.next()? {
        '1' => Team::Order,
        '2' => Team::Chaos,
        _ => return None,
    };
    if c.next()? != '_' {
        return None;
    }
    let lane = c.next()?;
    matches!(lane, 'L' | 'C' | 'R').then_some((team, lane))
}

/// Posição dos inibidores no mapa (coordenadas do jogo, as dos eventos de estrutura das partidas).
fn inhib_world(team: Team, lane: char) -> Option<(f64, f64)> {
    Some(match (team, lane) {
        (Team::Order, 'L') => (1171.0, 3571.0),
        (Team::Order, 'C') => (3203.0, 3208.0),
        (Team::Order, 'R') => (3452.0, 1236.0),
        (Team::Chaos, 'L') => (11261.0, 13676.0),
        (Team::Chaos, 'C') => (11598.0, 11667.0),
        (Team::Chaos, 'R') => (13604.0, 11316.0),
        _ => return None,
    })
}

/// Ponto do mapa (x para a direita, y para cima) na tela, dentro do minimapa.
pub fn minimap_point(r: &Rect, (x, y): (f64, f64)) -> (f64, f64) {
    (r.x + x / MAP_SIZE * r.w, r.y + (1.0 - y / MAP_SIZE) * r.h)
}

/// Inibidores caídos e quanto falta para voltarem (o jogo anuncia a queda para todos).
pub fn inhib_timers(game: &Game, my_team: Team, minimap: &Rect) -> Vec<InhibTimer> {
    let mut out: Vec<((Team, char), f64)> = Vec::new();
    for e in &game.events {
        let Some(key) = e.target.as_deref().and_then(parse_barracks) else {
            continue;
        };
        match e.name.as_str() {
            "InhibKilled" => {
                out.retain(|(k, _)| *k != key);
                out.push((key, e.time));
            }
            "InhibRespawned" => out.retain(|(k, t)| *k != key || *t > e.time),
            _ => {}
        }
    }
    out.into_iter()
        .filter_map(|((team, lane), killed)| {
            let seconds = killed + INHIB_RESPAWN - game.time;
            if seconds <= 0.0 {
                return None;
            }
            let (x, y) = minimap_point(minimap, inhib_world(team, lane)?);
            Some(InhibTimer {
                x,
                y,
                seconds,
                ally: team == my_team,
            })
        })
        .collect()
}

/// Ouro em itens: preço total de cada item (sem consumíveis e berloques).
pub fn items_value(items: &[(i64, u32)], assets: &Assets) -> u32 {
    items
        .iter()
        .filter(|(id, _)| !assets.item_has(*id, "Consumable") && !assets.item_has(*id, "Trinket"))
        .map(|(id, _)| assets.items.get(id).map_or(0, |i| i.price))
        .sum()
}

/// Ouro que falta para `id` descontando os componentes em `owned` (cada um usado uma vez). O
/// próprio item não conta como componente dele: só as partes são procuradas em `owned`.
fn cost_without(id: i64, owned: &mut Vec<i64>, assets: &Assets, depth: u8) -> u32 {
    let Some(item) = assets.items.get(&id) else {
        return 0;
    };
    if depth > 6 || item.from.is_empty() {
        return item.price;
    }
    let price = |c: &i64| assets.items.get(c).map_or(0, |i| i.price);
    let combine = item.price.saturating_sub(item.from.iter().map(price).sum());
    combine
        + item
            .from
            .iter()
            .map(|&c| match owned.iter().position(|x| *x == c) {
                Some(pos) => {
                    owned.swap_remove(pos);
                    0
                }
                None => cost_without(c, owned, assets, depth + 1),
            })
            .sum::<u32>()
}

/// Ouro que falta para `target` descontando os componentes que você tem (cada um usado uma vez).
pub fn remaining_cost(target: i64, owned: &[i64], assets: &Assets) -> u32 {
    cost_without(target, &mut owned.to_vec(), assets, 0)
}

/// Componentes de `id` que faltam, com o ouro que falta para cada um: a mesma conta do
/// `cost_without` (cada componente que você tem desconta uma vez só), anotando no caminho cada
/// parte que não está na mochila (inclusive as de dentro de outra parte).
fn missing_parts(id: i64, owned: &mut Vec<i64>, assets: &Assets, depth: u8) -> Vec<(i64, u32)> {
    let mut out = Vec::new();
    let Some(item) = assets.items.get(&id) else {
        return out;
    };
    if depth > 6 {
        return out;
    }
    for &c in &item.from {
        match owned.iter().position(|x| *x == c) {
            Some(pos) => {
                owned.swap_remove(pos);
            }
            None => {
                // As partes da parte primeiro: o que você tem dela já sai do preço dela.
                let before = owned.clone();
                let inner = missing_parts(c, owned, assets, depth + 1);
                let cost = cost_without(c, &mut before.clone(), assets, depth + 1);
                out.extend(inner);
                out.push((c, cost));
            }
        }
    }
    out
}

/// Inventário cheio: as 6 casas de item ocupadas (o berloque tem a casa dele). Cada entrada da
/// lista da API ocupa uma casa (poções empilhadas são uma entrada só).
fn bag_full(me: &Player, assets: &Assets) -> bool {
    me.items
        .iter()
        .filter(|(id, _)| !assets.item_has(*id, "Trinket"))
        .count()
        >= 6
}

/// Próximo item do build que você ainda não tem, quando o ouro da mochila dá. Se o item todo ainda
/// não dá, o componente mais caro dele que o ouro compra (os que você tem não contam de novo); se
/// nenhum dá, nada. Item que não se compra (upgrade de missão ou que vem sozinho,
/// `Assets::item_root`) conta como o item de onde sai: com o World Atlas, o Bloodsong do build já
/// está a caminho; sem ele, o lembrete é o Atlas. O componente só depois do primeiro item (antes
/// disso o que se compra é o início, que não está no caminho do build) e, com as 6 casas cheias, só
/// o que junta algo da mochila. O item inteiro aparece mesmo com a mochila cheia, como sempre foi:
/// a API pode listar itens que não ocupam casa (não conferido numa partida).
pub fn next_item(path: &[i64], me: &Player, gold: f64, assets: &Assets) -> Option<NextItem> {
    let owned: Vec<i64> = me.items.iter().map(|(id, _)| *id).collect();
    let roots: Vec<i64> = owned.iter().map(|id| assets.item_root(*id)).collect();
    // Só cabe uma bota: com qualquer uma completa na mochila (mesmo outra que não a do build), as
    // botas do build saem do lembrete. Com a simples, a completa continua nele.
    let has_boots = owned.iter().any(|id| assets.is_finished_boots(*id));
    let (target, cost) = path
        .iter()
        .map(|id| assets.item_root(*id))
        .filter(|root| !roots.contains(root))
        .filter(|root| !(has_boots && assets.item_has(*root, "Boots")))
        // Custo zero (item fora do `items.json`): pula em vez de travar o lembrete.
        .map(|root| (root, cost_without(root, &mut owned.clone(), assets, 0)))
        .find(|(_, cost)| *cost > 0)?;
    if gold >= f64::from(cost) {
        return Some(NextItem {
            id: target,
            cost,
            part: None,
        });
    }
    // Na fonte, só com o berloque e consumíveis: o ouro é do item de início, não de um componente.
    let started = me
        .items
        .iter()
        .any(|(id, _)| !assets.item_has(*id, "Trinket") && !assets.item_has(*id, "Consumable"));
    if !started {
        return None;
    }
    let full = bag_full(me, assets);
    let price = |id: i64| assets.items.get(&id).map_or(0, |i| i.price);
    // Com a mochila cheia, só cabe o componente que gasta algo dela (custa menos que o preço cheio).
    let fits = |id: i64, cost: u32| !full || cost < price(id);
    // O item todo não dá: o componente mais caro que dá (pelo preço cheio, que é o quanto ele
    // adianta o item; empate, o que falta menos).
    let (part, cost) = missing_parts(target, &mut owned.clone(), assets, 0)
        .into_iter()
        .filter(|(id, cost)| *cost > 0 && gold >= f64::from(*cost) && fits(*id, *cost))
        .max_by_key(|(id, cost)| (price(*id), std::cmp::Reverse(*cost)))?;
    Some(NextItem {
        id: target,
        cost,
        part: Some(part),
    })
}

const SKILLS: [char; 4] = ['Q', 'W', 'E', 'R'];

/// Dá para subir a habilidade `slot` (0..3 = Q/W/E/R) de `rank` para `rank + 1` no nível `level`?
/// Básicas: nível máximo 5, rank N no nível 2N − 1. Ultimate: 6, 11 e 16.
fn can_level(slot: usize, rank: u32, level: u32) -> bool {
    if slot == 3 {
        rank < 3 && level >= 6 + 5 * rank
    } else {
        rank < 5 && level > 2 * rank
    }
}

/// Prioridade de maximizar as básicas: a ordem em que chegam ao nível 5 no build (as que não
/// chegam, pelo número de pontos).
pub fn max_order(order: &str) -> Vec<char> {
    let basics = ['Q', 'W', 'E'];
    let mut count = [0u32; 3];
    let mut out: Vec<char> = Vec::new();
    for c in order.chars() {
        if let Some(i) = basics.iter().position(|x| *x == c) {
            count[i] += 1;
            if count[i] == 5 {
                out.push(c);
            }
        }
    }
    let mut rest: Vec<usize> = (0..3).filter(|i| !out.contains(&basics[*i])).collect();
    rest.sort_by_key(|i| std::cmp::Reverse(count[*i]));
    out.extend(rest.into_iter().map(|i| basics[i]));
    out
}

/// Próxima habilidade pela ordem do build, só quando você tem ponto para gastar. Segue a ordem a
/// partir do que você já subiu; depois do fim dela (ou se nada dela cabe agora), a ultimate e as
/// básicas pela prioridade de maximizar. É uma sugestão: a escolha continua sendo do jogador.
pub fn next_skill(order: &str, ranks: [u32; 4], level: u32) -> Option<NextSkill> {
    let spent: u32 = ranks.iter().sum();
    // Campeões que começam com a ultimate (Jayce, Nidalee, Elise…) gastam mais que o nível: nada.
    if order.is_empty() || spent >= level {
        return None;
    }
    let idx = |c: char| SKILLS.iter().position(|x| *x == c);
    let mut planned = [0u32; 4];
    let mut pick = None;
    for c in order.chars() {
        let Some(i) = idx(c) else { continue };
        planned[i] += 1;
        if planned[i] > ranks[i] && can_level(i, ranks[i], level) {
            pick = Some(i);
            break;
        }
    }
    let prio = max_order(order);
    let pick = pick.or_else(|| {
        std::iter::once('R')
            .chain(prio.iter().copied())
            .filter_map(idx)
            .find(|&i| can_level(i, ranks[i], level))
    })?;
    Some(NextSkill {
        key: SKILLS[pick].to_string(),
        order: prio.iter().map(char::to_string).collect(),
    })
}

/// Volta do dragão e do Barão pelos abates (o jogo anuncia os dois para todos). O primeiro
/// nascimento o jogo já mostra; aqui só a volta depois de um abate.
pub fn objective_timers(game: &Game) -> Vec<ObjectiveTimer> {
    let mut out = Vec::new();
    let mut push = |kind: &str, killed: f64, respawn: f64| {
        let seconds = killed + respawn - game.time;
        if seconds > 0.0 {
            out.push(ObjectiveTimer {
                kind: kind.into(),
                seconds,
                soon: seconds <= OBJECTIVE_WARN,
            });
        }
    };
    let elder = |e: &&live::Event| e.dragon.as_deref() == Some("Elder");
    let dragons: Vec<&live::Event> = game
        .events
        .iter()
        .filter(|e| e.name == "DragonKill")
        .collect();
    if let Some(last) = dragons.last() {
        let elemental = dragons.iter().filter(|e| !elder(e)).count();
        // Alma = 4 dragões de um time. Sem saber quem matou (seriam nomes), com 4 a 6 dragões no
        // total não dá para saber se alguém já tem a alma; com 7, alguém tem.
        let (kind, respawn) = if elder(last) || elemental >= 7 {
            ("elder", ELDER_RESPAWN)
        } else if elemental >= 4 {
            ("dragonOrElder", DRAGON_RESPAWN)
        } else {
            ("dragon", DRAGON_RESPAWN)
        };
        push(kind, last.time, respawn);
    }
    if let Some(last) = game.events.iter().rev().find(|e| e.name == "BaronKill") {
        push("baron", last.time, BARON_RESPAWN);
    }
    out
}

/// Você contra o inimigo da sua posição (só quando a API dá as posições).
pub fn opponent(game: &Game, me: &Player, assets: &Assets) -> Option<Opponent> {
    if me.position.is_empty() || me.position == "NONE" {
        return None;
    }
    let e = game
        .players
        .iter()
        .find(|p| p.team != me.team && p.position == me.position)?;
    Some(Opponent {
        alias: e.alias.clone(),
        cs: i64::from(me.cs) - i64::from(e.cs),
        level: i64::from(me.level) - i64::from(e.level),
        gold: i64::from(items_value(&me.items, assets)) - i64::from(items_value(&e.items, assets)),
    })
}

/// KDA, participação em abates e visão por minuto (só os seus números e o placar do seu time).
pub fn stats(game: &Game, me: &Player) -> Stats {
    let team_kills: u32 = game
        .players
        .iter()
        .filter(|p| p.team == me.team)
        .map(|p| p.kills)
        .sum();
    let ka = f64::from(me.kills + me.assists);
    Stats {
        kills: me.kills,
        deaths: me.deaths,
        assists: me.assists,
        kda: ka / f64::from(me.deaths.max(1)),
        kill_share: (team_kills > 0).then(|| (ka / f64::from(team_kills)).min(1.0)),
        vision_per_min: if game.time >= 60.0 {
            me.ward_score / (game.time / 60.0)
        } else {
            0.0
        },
    }
}

/// Sem berloque depois do começo da partida (no Summoner's Rift).
pub fn missing_trinket(game: &Game, me: &Player, assets: &Assets) -> bool {
    game.map == RIFT_MAP
        && game.time >= TRINKET_GRACE
        && !me
            .items
            .iter()
            .any(|(id, _)| assets.item_has(*id, "Trinket"))
}

/// Ordem das linhas do placar: por posição quando todos têm uma diferente (ranqueada), senão a
/// da API.
fn rows(mut v: Vec<&Player>) -> Vec<&Player> {
    let idx = |p: &&Player| POSITIONS.iter().position(|x| *x == p.position);
    let mut seen = 0u8;
    let distinct = v.iter().all(|p| {
        idx(p).is_some_and(|i| {
            let bit = 1u8 << i;
            let new = seen & bit == 0;
            seen |= bit;
            new
        })
    });
    if distinct {
        v.sort_by_key(idx);
    }
    v
}

/// Seu time e o inimigo, por linha do placar (aliados à esquerda).
fn teams(game: &Game, my_team: Team) -> (Vec<&Player>, Vec<&Player>) {
    let (allies, enemies): (Vec<&Player>, _) = game.players.iter().partition(|p| p.team == my_team);
    (rows(allies), rows(enemies))
}

/// Diferença de ouro em itens de cada par de rotas, no meio do placar.
pub fn lane_diffs(game: &Game, my_team: Team, assets: &Assets, w: f64, h: f64) -> Vec<LaneDiff> {
    let (allies, enemies) = teams(game, my_team);
    allies
        .iter()
        .zip(&enemies)
        .take(5)
        .enumerate()
        .filter_map(|(row, (a, e))| {
            let diff =
                i64::from(items_value(&a.items, assets)) - i64::from(items_value(&e.items, assets));
            if diff == 0 {
                return None;
            }
            let (x, y) = hud::scoreboard_row_center(row, w, h);
            Some(LaneDiff {
                x,
                y,
                gold: u32::try_from(diff.unsigned_abs()).unwrap_or(u32::MAX),
                ally_ahead: diff > 0,
            })
        })
        .collect()
}

/// Ouro em itens do seu time menos o do inimigo.
pub fn team_diff(game: &Game, my_team: Team, assets: &Assets) -> f64 {
    let (allies, enemies) = teams(game, my_team);
    let sum = |v: &[&Player]| -> f64 {
        v.iter()
            .map(|p| f64::from(items_value(&p.items, assets)))
            .sum()
    };
    sum(&allies) - sum(&enemies)
}

/// Pontos do gráfico (um a cada 10 s de jogo, desde que o app viu a partida).
#[derive(Debug, Default, Clone)]
pub struct GoldHistory {
    points: Vec<(f64, f64)>,
}

impl GoldHistory {
    pub fn push(&mut self, time: f64, diff: f64) {
        // Partida nova (ou o tempo voltou): começa de novo.
        if self.points.last().is_some_and(|(t, _)| time + 1.0 < *t) {
            self.points.clear();
        }
        match self.points.last() {
            Some((t, _)) if time - t < GRAPH_STEP => {}
            _ => self.points.push((time, diff)),
        }
    }
    /// Os pontos guardados mais o de agora.
    pub fn with_now(&self, time: f64, diff: f64) -> Vec<(f64, f64)> {
        let mut v = self.points.clone();
        if v.last().is_none_or(|(t, _)| time > *t) {
            v.push((time, diff));
        }
        v
    }
    pub fn clear(&mut self) {
        self.points.clear();
    }
}

/// Gráfico embaixo do placar, sempre do mesmo tamanho para a resolução.
pub fn graph_rect(w: f64, h: f64) -> Rect {
    let sb = hud::scoreboard(w, h);
    let k = hud::ui_scale(w, h);
    let (gw, gh) = (620.0 * k, 150.0 * k);
    Rect {
        x: sb.x + (sb.w - gw) / 2.0,
        y: sb.y + sb.h + 10.0 * k,
        w: gw,
        h: gh,
    }
}

/// Você na lista de jogadores: pelo campeão travado na seleção (o app não lê nomes). Sem ele (app
/// aberto no meio da partida), pelos ids das suas habilidades: "ChogathQ" começa com o alias do
/// campeão. Vale o alias mais comprido ("ViegoQ" também começa com "Vi"). Às cegas os dois times
/// podem ter o mesmo campeão: aí desempata pelo seu lado (`side`) e pelo seu nível (`untie`).
pub(crate) fn find_me<'a>(
    game: &'a Game,
    alias: Option<&str>,
    side: Option<Team>,
) -> Option<&'a Player> {
    if let Some(alias) = alias {
        let locked: Vec<&Player> = game
            .players
            .iter()
            .filter(|p| p.alias.eq_ignore_ascii_case(alias))
            .collect();
        if !locked.is_empty() {
            return untie(game, locked, side);
        }
    }
    // "chogathq" começa com "Chogath", sem diferença de maiúsculas (e sem alocar).
    let starts = |id: &str, alias: &str| {
        id.as_bytes()
            .get(..alias.len())
            .is_some_and(|head| head.eq_ignore_ascii_case(alias.as_bytes()))
    };
    let matches =
        |p: &&Player| !p.alias.is_empty() && game.ability_ids.iter().any(|i| starts(i, &p.alias));
    let longest = game
        .players
        .iter()
        .filter(matches)
        .map(|p| p.alias.len())
        .max()?;
    // Dois aliases do mesmo tamanho que começam o mesmo id são o mesmo campeão.
    let found = game
        .players
        .iter()
        .filter(matches)
        .filter(|p| p.alias.len() == longest)
        .collect();
    untie(game, found, side)
}

/// Um só candidato: é você. Mais de um (o mesmo campeão nos dois times): fica o do seu lado, depois
/// o do seu nível; o desempate que tiraria todos é ignorado. Continuando empatado, ninguém.
fn untie<'a>(game: &Game, mut found: Vec<&'a Player>, side: Option<Team>) -> Option<&'a Player> {
    if found.len() > 1
        && let Some(side) = side
        && found.iter().any(|p| p.team == side)
    {
        found.retain(|p| p.team == side);
    }
    if found.len() > 1
        && let Some(level) = game.level
        && found.iter().any(|p| p.level == level)
    {
        found.retain(|p| p.level == level);
    }
    match found.as_slice() {
        [p] => Some(p),
        _ => None,
    }
}

pub struct Inputs<'a> {
    pub game: &'a Game,
    pub me: &'a Me,
    pub assets: Option<&'a Assets>,
    pub hud: HudConfig,
    pub settings: &'a OverlaySettings,
    pub w: f64,
    pub h: f64,
}

/// Monta o quadro da janela. `history` recebe o ponto de agora.
pub fn build_frame(i: &Inputs, history: &mut GoldHistory) -> Frame {
    let (w, h, s) = (i.w, i.h, i.settings);
    let me = i.me.find(i.game);
    let my_team = me.map_or(Team::Order, |p| p.team);
    let minimap = hud::minimap(w, h, &i.hud);
    let mut f = Frame {
        width: w,
        height: h,
        scale: hud::ui_scale(w, h),
        game_time: i.game.time,
        minimap: Some(minimap),
        scoreboard: Some(hud::scoreboard(w, h)),
        settings: s.clone(),
        ..Default::default()
    };
    // Inibidores: posições do Summoner's Rift.
    if s.inhibitors && i.game.map == 11 {
        f.inhibitors = inhib_timers(i.game, my_team, &minimap);
    }
    let aram = i.game.map == ARAM_MAP;
    // Cartas: só no Desordem, e só as do campeão que você está jogando mesmo.
    if s.cards && i.game.mode == MAYHEM_GAME_MODE {
        f.cards = me.and_then(|p| i.me.cards_of(&p.alias)).cloned();
    }
    if s.objectives && i.game.map == RIFT_MAP {
        f.objectives = objective_timers(i.game);
    }
    // Nascimentos e ondas: regras do Summoner's Rift das partidas normais (não do treino de
    // outros modos no mesmo mapa).
    let rift = i.game.map == RIFT_MAP && i.game.mode == RIFT_GAME_MODE;
    if s.spawns && rift {
        f.objectives.extend(
            waves::spawns(i.game.time)
                .into_iter()
                .map(|(kind, seconds)| ObjectiveTimer {
                    kind: kind.into(),
                    seconds,
                    soon: seconds <= OBJECTIVE_WARN,
                }),
        );
    }
    if s.waves
        && rift
        && let Some((seconds, _)) = waves::next_cannon(i.game.time, waves::first_wave(i.game))
    {
        f.objectives.push(ObjectiveTimer {
            kind: "cannon".into(),
            seconds,
            soon: false,
        });
    }
    if s.skill_order
        && me.is_some()
        && let (Some(ranks), Some(level)) = (i.game.abilities, i.game.level)
    {
        f.next_skill = next_skill(&i.me.skills, ranks, level);
    }
    if s.stats
        && let Some(p) = me
    {
        f.stats = Some(stats(i.game, p));
    }
    // No ARAM não há rotas: CS por minuto e diferença por rota não dizem nada.
    if s.cs_per_min
        && !aram
        && let Some(p) = me
        && i.game.time >= 60.0
    {
        f.cs = Some(Cs {
            total: p.cs,
            per_min: f64::from(p.cs) / (i.game.time / 60.0),
        });
    }
    if let Some(assets) = i.assets {
        if s.next_item
            && let Some(p) = me
        {
            f.next_item = next_item(i.me.active_path(p, assets), p, i.game.gold, assets);
        }
        if s.opponent
            && !aram
            && let Some(p) = me
        {
            f.opponent = opponent(i.game, p, assets);
        }
        // Rift e ARAM (na Arena os itens são outros).
        if s.counter_items
            && (i.game.map == RIFT_MAP || aram)
            && let Some(p) = me
        {
            let style = Profile::of_game(
                &p.items.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
                i.me.plan(assets),
                assets,
            )
            .and_then(|pr| pr.style());
            f.counters = crate::counter::counters(i.game, p, style, assets);
        }
        if s.trinket
            && let Some(p) = me
        {
            f.no_trinket = missing_trinket(i.game, p, assets);
        }
        if s.gold_diff && !aram && me.is_some() {
            f.lanes = lane_diffs(i.game, my_team, assets, w, h);
        }
        if me.is_some() {
            let diff = team_diff(i.game, my_team, assets);
            history.push(i.game.time, diff);
            if s.gold_graph {
                f.graph = Some(Graph {
                    rect: graph_rect(w, h),
                    points: history.with_now(i.game.time, diff),
                });
            }
        }
    }
    f
}

/// Cartas de exemplo do modo de ajuste (sem nomes de cartas de verdade: só para posicionar).
fn preview_cards() -> Arc<Cards> {
    use crate::mayhem::{Card, Rarity, Tag};
    let list = |rarity: Rarity, label: &str| -> Vec<Card> {
        [
            Tag::Strong,
            Tag::Combo,
            Tag::Build,
            Tag::Popular,
            Tag::Popular,
            Tag::Popular,
        ]
        .into_iter()
        .enumerate()
        .map(|(i, tag)| Card {
            name: format!("{label} {}", i + 1),
            icon: String::new(),
            rarity,
            pick_rate: 60.0 - 7.0 * i as f64,
            tag,
            off: false,
        })
        .collect()
    };
    Arc::new(Cards {
        champion_id: 0,
        patch: String::new(),
        date: String::new(),
        prismatic: list(Rarity::Prismatic, "◆"),
        gold: list(Rarity::Gold, "●"),
        silver: list(Rarity::Silver, "○"),
        combos: Vec::new(),
        avoid: Vec::new(),
        by_build: true,
        style: Some(Style::Ap),
        ranked: Vec::new(),
    })
}

/// Quadro de exemplo para o modo de ajuste fora da partida.
pub fn preview_frame(settings: &OverlaySettings, hud_cfg: &HudConfig, w: f64, h: f64) -> Frame {
    let minimap = hud::minimap(w, h, hud_cfg);
    let (ix, iy) = minimap_point(&minimap, (11598.0, 11667.0));
    let points: Vec<(f64, f64)> = (0..=90)
        .map(|i| {
            let t = f64::from(i) * 10.0;
            (t, (t / 60.0).sin() * 900.0 + t * 6.0)
        })
        .collect();
    Frame {
        preview: true,
        edit: true,
        visible: true,
        tab: true,
        width: w,
        height: h,
        scale: hud::ui_scale(w, h),
        game_time: 900.0,
        minimap: Some(minimap),
        scoreboard: Some(hud::scoreboard(w, h)),
        inhibitors: vec![InhibTimer {
            x: ix,
            y: iy,
            seconds: 154.0,
            ally: false,
        }],
        next_item: Some(NextItem {
            id: 3068,
            cost: 2700,
            part: None,
        }),
        next_skill: Some(NextSkill {
            key: "Q".into(),
            order: vec!["Q".into(), "E".into(), "W".into()],
        }),
        objectives: vec![
            ObjectiveTimer {
                kind: "dragon".into(),
                seconds: 48.0,
                soon: true,
            },
            ObjectiveTimer {
                kind: "baron".into(),
                seconds: 215.0,
                soon: false,
            },
            ObjectiveTimer {
                kind: "herald".into(),
                seconds: 95.0,
                soon: false,
            },
            ObjectiveTimer {
                kind: "cannon".into(),
                seconds: 22.0,
                soon: false,
            },
        ],
        counters: vec![crate::counter::Counter {
            kind: "antiheal".into(),
            item: 3123,
            cost: 800,
            ready: true,
            amount: 3.0,
        }],
        cs: Some(Cs {
            total: 112,
            per_min: 7.5,
        }),
        opponent: Some(Opponent {
            alias: "Viego".into(),
            cs: 12,
            level: 1,
            gold: -450,
        }),
        stats: Some(Stats {
            kills: 4,
            deaths: 2,
            assists: 7,
            kda: 5.5,
            kill_share: Some(0.61),
            vision_per_min: 1.1,
        }),
        no_trinket: true,
        versus: Some(versus::preview()),
        lanes: (0..5)
            .map(|row| {
                let (x, y) = hud::scoreboard_row_center(row, w, h);
                LaneDiff {
                    x,
                    y,
                    gold: [200, 1350, 75, 900, 410][row],
                    ally_ahead: row % 2 == 0,
                }
            })
            .collect(),
        graph: Some(Graph {
            rect: graph_rect(w, h),
            points,
        }),
        cards: Some(preview_cards()),
        spells: [(103, 4, 0, 272.0), (31, 14, 2, 95.0)]
            .map(|(champion_id, spell, row, seconds)| {
                let r = hud::scoreboard_enemy_spell(row, 0, w, h);
                enemy_spells::View {
                    champion_id,
                    spell,
                    ready: 900.0 + seconds,
                    seconds,
                    x: r.x + r.w / 2.0,
                    y: r.y + r.h / 2.0,
                }
            })
            .to_vec(),
        scout: Some(scout::preview()),
        loading: false,
        goal: Some(crate::progress::preview().0),
        toast: Some(crate::progress::preview().1),
        settings: settings.clone(),
    }
}

// ---------------------------------------------------------------- janela

/// Área de desenho do jogo em pixels físicos da tela e se ele está em primeiro plano.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GameRect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
    pub foreground: bool,
}

#[cfg(windows)]
pub(crate) mod win {
    use super::GameRect;
    use windows_sys::Win32::Foundation::{GlobalFree, HWND, POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows_sys::Win32::System::Memory::{
        GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock,
    };
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GetClientRect, GetCursorPos, GetForegroundWindow, HWND_TOPMOST, IsIconic,
        SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetForegroundWindow,
        SetWindowPos,
    };

    /// Texto ASCII terminado em zero para UTF-16, na compilação (o laço não aloca nada).
    const fn wide<const N: usize>(s: &[u8; N]) -> [u16; N] {
        let mut out = [0u16; N];
        let mut i = 0;
        while i < N {
            out[i] = s[i] as u16;
            i += 1;
        }
        out
    }
    /// Título da janela do jogo (classe `RiotWindowClass`).
    static TITLE: [u16; 30] = wide(b"League of Legends (TM) Client\0");

    fn find() -> HWND {
        // SAFETY: só procura a janela pelo título (texto terminado em zero, estático).
        unsafe { FindWindowW(std::ptr::null(), TITLE.as_ptr()) }
    }

    /// Área de desenho da janela do jogo.
    pub fn game_rect() -> Option<GameRect> {
        let hwnd = find();
        // SAFETY: chamadas Win32 só de leitura, com buffers válidos durante a chamada.
        unsafe {
            if hwnd.is_null() || IsIconic(hwnd) != 0 {
                return None;
            }
            let mut r = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            if GetClientRect(hwnd, &mut r) == 0 {
                return None;
            }
            let mut p = POINT { x: 0, y: 0 };
            if ClientToScreen(hwnd, &mut p) == 0 {
                return None;
            }
            let (w, h) = ((r.right - r.left).max(0), (r.bottom - r.top).max(0));
            // Em tela cheia, fora do jogo (Alt+Tab) a janela fica com 1×1: conta como escondida.
            if w < 100 || h < 100 {
                return None;
            }
            // Um widget de navegador com o foco (`web.rs`) conta como o jogo: ele fica por cima.
            let fg = GetForegroundWindow();
            Some(GameRect {
                x: p.x,
                y: p.y,
                w: w.unsigned_abs(),
                h: h.unsigned_abs(),
                foreground: fg == hwnd
                    || crate::web::is_ours(fg as isize)
                    || super::is_overlay(fg as isize),
            })
        }
    }

    /// Jogo aberto (mesmo minimizado).
    pub fn game_running() -> bool {
        !find().is_null()
    }

    /// Janela do jogo (0 = fechado).
    pub fn game_window() -> isize {
        find() as isize
    }

    /// Janela em primeiro plano agora.
    pub fn foreground() -> isize {
        // SAFETY: só lê qual janela está em primeiro plano.
        unsafe { GetForegroundWindow() as isize }
    }

    /// Devolve o primeiro plano a uma janela (o jogo, quando o mouse sai de um widget de navegador
    /// que ganhou o foco). Não manda tecla nem clique: só troca a janela ativa.
    pub fn activate(hwnd: isize) -> bool {
        // SAFETY: a janela pode ter fechado; aí a chamada só falha.
        hwnd != 0 && unsafe { SetForegroundWindow(hwnd as HWND) } != 0
    }

    /// Põe a janela (nossa) no topo das que ficam sempre por cima, sem ativar nem mostrar. O Tauri
    /// só mexe na ordem quando a opção muda; o overlay no modo de ajuste ganha o foco e sobe.
    pub fn raise(hwnd: isize) {
        if hwnd == 0 {
            return;
        }
        // SAFETY: só muda a ordem da janela; assíncrono, não espera a thread dela.
        unsafe {
            SetWindowPos(
                hwnd as HWND,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
            );
        }
    }

    /// Tecla segurada agora (só leitura do estado do teclado).
    pub fn key_down(vk: u32) -> bool {
        let Ok(vk) = i32::try_from(vk) else {
            return false;
        };
        // SAFETY: só lê o estado da tecla.
        // Bit mais alto ligado (valor negativo) = tecla segurada.
        unsafe { GetAsyncKeyState(vk) < 0 }
    }

    /// Posição do cursor na tela, em pixels físicos.
    pub fn cursor() -> Option<(i32, i32)> {
        let mut p = POINT { x: 0, y: 0 };
        // SAFETY: só lê a posição, com buffer válido durante a chamada.
        (unsafe { GetCursorPos(&mut p) } != 0).then_some((p.x, p.y))
    }

    /// Põe o texto na área de transferência. `false` = outro programa está com ela aberta.
    pub fn copy(text: &str) -> bool {
        const CF_UNICODETEXT: u32 = 13;
        let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
        // SAFETY: a memória é alocada com o tamanho do texto, copiada com ela travada, e passa a
        // ser do sistema se `SetClipboardData` der certo (senão é liberada aqui).
        unsafe {
            if OpenClipboard(std::ptr::null_mut()) == 0 {
                return false;
            }
            EmptyClipboard();
            let mem = GlobalAlloc(GMEM_MOVEABLE, std::mem::size_of_val(wide.as_slice()));
            let mut ok = false;
            if !mem.is_null() {
                let dst = GlobalLock(mem).cast::<u16>();
                if !dst.is_null() {
                    std::ptr::copy_nonoverlapping(wide.as_ptr(), dst, wide.len());
                    GlobalUnlock(mem);
                    ok = !SetClipboardData(CF_UNICODETEXT, mem).is_null();
                }
                if !ok {
                    GlobalFree(mem);
                }
            }
            CloseClipboard();
            ok
        }
    }
}

#[cfg(not(windows))]
pub(crate) mod win {
    use super::GameRect;
    pub fn game_window() -> isize {
        0
    }
    pub fn foreground() -> isize {
        0
    }
    pub fn activate(_hwnd: isize) -> bool {
        false
    }
    pub fn raise(_hwnd: isize) {}
    /// Fora do Windows (desenvolvimento) não há jogo: o overlay só abre no modo de ajuste.
    pub fn game_rect() -> Option<GameRect> {
        None
    }
    pub fn game_running() -> bool {
        false
    }
    pub fn key_down(_vk: u32) -> bool {
        false
    }
    pub fn cursor() -> Option<(i32, i32)> {
        None
    }
    pub fn copy(_text: &str) -> bool {
        false
    }
}

/// Cria a janela (se preciso) e põe sobre `r`. Só na thread principal: é ela que serializa a
/// janela entre o laço da partida e o modo de ajuste.
fn show_window(app: &AppHandle, r: GameRect, interactive: bool) {
    let win = match app.get_webview_window(LABEL) {
        Some(win) => win,
        None => {
            let built = WebviewWindowBuilder::new(
                app,
                LABEL,
                // Só o hash: `index.html#overlay` virava a rota `/index.html`, que o
                // SvelteKit não conhece (página de erro 404 no lugar do overlay).
                WebviewUrl::App("#overlay".into()),
            )
            .title("Lobby Companion Overlay")
            // `transparent` liga o foco: o `focused(false)` tem que vir depois.
            .transparent(true)
            .decorations(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .shadow(false)
            .resizable(false)
            .focused(false)
            .focusable(false)
            .build();
            match built {
                Ok(win) => win,
                Err(e) => {
                    eprintln!("[overlay] erro ao criar a janela: {e}");
                    return;
                }
            }
        }
    };
    #[cfg(windows)]
    OVERLAY_HWND.store(
        win.hwnd().map(|h| h.0 as isize).unwrap_or(0),
        Ordering::Relaxed,
    );
    let _ = win.set_position(tauri::PhysicalPosition::new(r.x, r.y));
    let _ = win.set_size(tauri::PhysicalSize::new(r.w, r.h));
    let _ = win.set_focusable(interactive);
    let _ = win.set_ignore_cursor_events(!interactive);
    if interactive {
        let _ = win.set_focus();
    }
    // Os widgets de navegador ficam por cima do overlay.
    crate::web::raise_all();
}

/// `show_window` na thread principal.
fn place_window(app: &AppHandle, r: GameRect, interactive: bool) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || show_window(&handle, r, interactive));
}

fn destroy_window(app: &AppHandle) {
    OVERLAY_HWND.store(0, Ordering::Relaxed);
    if let Some(w) = app.get_webview_window(LABEL) {
        let _ = w.destroy();
    }
}

fn close_window(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || destroy_window(&handle));
}

/// Área do monitor principal (modo de ajuste sem partida).
fn primary_rect(app: &AppHandle) -> GameRect {
    let m = app.primary_monitor().ok().flatten();
    let (pos, size) = m.map_or(((0, 0), (1920, 1080)), |m| {
        (
            (m.position().x, m.position().y),
            (m.size().width, m.size().height),
        )
    });
    GameRect {
        x: pos.0,
        y: pos.1,
        w: size.0,
        h: size.1,
        foreground: true,
    }
}

/// Lê o `game.cfg` (só leitura). O caminho vem de fora: achar a instalação lê outro arquivo e
/// testa vários lugares, então o laço da partida procura uma vez só.
fn read_game_cfg(path: Option<&Path>) -> hud::GameCfg {
    path.and_then(|p| std::fs::read_to_string(p).ok())
        .map(|t| hud::parse_game_cfg(&t))
        .unwrap_or_default()
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// Jogo aberto (mesmo minimizado).
pub fn game_running() -> bool {
    win::game_running()
}

/// Com o overlay ligado, troca a tela cheia do jogo por "Sem bordas" no `game.cfg` (pedido do
/// usuário em 2026-11-27: em tela cheia exclusiva janela nenhuma aparece por cima, e desenhar
/// dentro do jogo exigiria injeção). Só com o jogo fechado: ele regrava o arquivo ao sair. O
/// `[General]` não vai para o `PersistedSettings.json` (sincronizado com o servidor), então basta
/// o `game.cfg`. `true` = trocou (a janela avisa o jogador).
pub fn ensure_borderless() -> bool {
    if win::game_running() {
        return false;
    }
    let Some(path) = crate::lcu::game_cfg_path() else {
        return false;
    };
    let before = modified(&path);
    let Some(new) = std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| hud::set_borderless(&t))
    else {
        return false;
    };
    // Grava ao lado e troca: o arquivo nunca fica pela metade. Antes da troca, confere de novo:
    // se o jogo abriu ou alguém (cliente, jogo) gravou o arquivo depois da leitura, não mexe (a
    // troca apagaria o que foi gravado; fica para a próxima seleção).
    let tmp = path.with_extension("cfg.lc-tmp");
    let ok = std::fs::write(&tmp, new).is_ok()
        && !win::game_running()
        && modified(&path) == before
        && std::fs::rename(&tmp, &path).is_ok();
    if ok {
        eprintln!("[overlay] game.cfg: tela cheia trocada por Sem bordas");
    } else {
        let _ = std::fs::remove_file(&tmp);
        eprintln!("[overlay] game.cfg: não deu para gravar a troca para Sem bordas");
    }
    ok
}

/// Diagnóstico no terminal (`npm run tauri dev`): só quando a mensagem muda, sem nomes.
fn note(last: &mut String, msg: &str) {
    if last != msg {
        eprintln!("[overlay] {msg}");
        msg.clone_into(last);
    }
}

/// Aviso do modo de vídeo: em tela cheia exclusiva o Windows não desenha janela nenhuma por cima.
fn window_mode_note(cfg: &hud::GameCfg) -> String {
    match cfg.window_mode {
        Some(0) => "game.cfg: WindowMode=0 (tela cheia). Janela nenhuma aparece por cima do jogo \
                    nesse modo; o app troca para \"Sem bordas\" na próxima seleção de campeões"
            .into(),
        Some(m) => format!("game.cfg: WindowMode={m}"),
        None => "game.cfg: sem WindowMode (arquivo não achado?)".into(),
    }
}

fn in_game(phase: &str) -> bool {
    matches!(phase, "GameStart" | "InProgress" | "Reconnect")
}

/// Liga ou desliga o modo de ajuste (bandeja, configurações ou o botão "Concluir" do overlay).
pub fn set_edit(app: &AppHandle, on: bool) {
    let Some(st) = app.try_state::<Arc<OverlayState>>() else {
        return;
    };
    st.edit.store(on, Ordering::Relaxed);
    // Na partida, o laço ajusta a janela na próxima volta.
    if st.running.load(Ordering::SeqCst) {
        return;
    }
    let st = st.inner().clone();
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let preview = if on {
            let shared = app.state::<Arc<Shared>>().inner().clone();
            let settings = shared.settings.lock().await.overlay.clone();
            let r = primary_rect(&app);
            let hud = read_game_cfg(crate::lcu::game_cfg_path().as_deref()).hud;
            // Os widgets de navegador aparecem com o exemplo, para pôr no lugar e no tamanho.
            crate::web::sync(&app, &settings, Some(r), true);
            Some((
                r,
                preview_frame(&settings, &hud, f64::from(r.w), f64::from(r.h)),
            ))
        } else {
            None
        };
        let handle = app.clone();
        // A decisão fica na thread principal, a mesma que mexe na janela para o laço da partida:
        // se a partida começou nesse meio-tempo, a janela é do laço (nada de prévia por cima do
        // jogo, nem fechar a janela da partida).
        let _ = app.run_on_main_thread(move || {
            if st.running.load(Ordering::SeqCst) {
                return;
            }
            match preview {
                Some((r, frame)) => {
                    show_window(&handle, r, true);
                    // A janela recém-criada pede o quadro com `overlay_frame` quando carrega.
                    let _ = handle.emit_to(LABEL, "overlay", &frame);
                    *lock(&LAST) = Some(frame);
                }
                None => {
                    destroy_window(&handle);
                    let app = handle.clone();
                    tauri::async_runtime::spawn(async move { crate::web::stop(&app) });
                }
            }
        });
    });
}

/// Último quadro (a janela pede ao carregar).
static LAST: Mutex<Option<Frame>> = Mutex::new(None);

pub fn last_frame() -> Option<Frame> {
    lock(&LAST).clone()
}

/// Laço da partida: começa em `GameStart`/`InProgress` e termina quando a partida acaba.
pub async fn run(app: AppHandle, shared: Arc<Shared>) {
    let Some(st) = app
        .try_state::<Arc<OverlayState>>()
        .map(|s| s.inner().clone())
    else {
        return;
    };
    // Chamado de novo a cada fase da partida (e a cada reconexão ao cliente): só um laço.
    if st.running.swap(true, Ordering::SeqCst) {
        return;
    }
    let Some(http) = live::client() else {
        st.running.store(false, Ordering::SeqCst);
        return;
    };
    loop {
        follow_game(&app, &shared, &st, &http).await;
        eprintln!("[overlay] partida acabou");
        // As threads da tecla do placar e da leitura das cartas saem.
        st.session.fetch_add(1, Ordering::SeqCst);
        st.edit.store(false, Ordering::Relaxed);
        *lock(&LAST) = None;
        close_window(&app);
        crate::web::stop(&app);
        st.running.store(false, Ordering::SeqCst);
        // Um `run` chamado entre a última olhada na fase e a linha de cima voltou sem fazer nada
        // (este laço ainda contava como rodando). Se a fase voltou para a partida (cliente
        // reconectado), este laço segue no lugar dele; se outro `run` já pegou a vez, termina.
        let again = in_game(&shared.snapshot.lock().await.phase);
        if !again || st.running.swap(true, Ordering::SeqCst) {
            break;
        }
    }
}

/// Copia e lê a faixa dos nomes das cartas no jogo aberto (diagnóstico `--ler-tela`).
#[cfg(windows)]
pub fn read_game_band(
    engine: &windows::Media::Ocr::OcrEngine,
) -> Option<(f64, f64, Vec<crate::offer::Word>)> {
    let r = win::game_rect()?;
    let words = read_band(engine, r)?;
    Some((f64::from(r.w), f64::from(r.h), words))
}

/// Palavras da faixa dos nomes, em pixels da área do jogo. A imagem é descartada aqui.
#[cfg(windows)]
fn read_band(
    engine: &windows::Media::Ocr::OcrEngine,
    r: GameRect,
) -> Option<Vec<crate::offer::Word>> {
    let b = crate::offer::band(f64::from(r.w), f64::from(r.h));
    let (bx, by) = (b.x.round(), b.y.round());
    let img = crate::offer::win::capture(
        r.x + bx as i32,
        r.y + by as i32,
        b.w.round() as i32,
        b.h.round() as i32,
    )?;
    let mut words = crate::offer::win::read(engine, &img).ok()?;
    for w in &mut words {
        w.x += bx;
        w.y += by;
    }
    Some(words)
}

/// Procura as cartas oferecidas na tela até a partida acabar e manda para a janela quando mudam
/// (`overlay-offered`). Com elas na tela, lê mais vezes (para o rerrolar aparecer logo).
#[cfg(windows)]
fn scan_offers(app: &AppHandle, st: &OverlayState, session: u32, locale: &str) {
    use crate::offer::{self, Offered};
    const IDLE: Duration = Duration::from_millis(600);
    const SHOWING: Duration = Duration::from_millis(250);
    let mut engine = None;
    let mut shown = offer::Shown::default();
    while st.session.load(Ordering::SeqCst) == session {
        let scan = lock(&st.scan).clone();
        let found = match scan {
            None => Vec::new(),
            Some(scan) => {
                if engine.is_none() {
                    engine = offer::win::engine(locale);
                    if engine.is_none() {
                        eprintln!("[overlay] cartas: o Windows não tem leitor de texto");
                        return;
                    }
                    eprintln!("[overlay] cartas: leitura da tela ligada");
                }
                let words = engine.as_ref().and_then(|e| read_band(e, scan.rect));
                let (w, h) = (f64::from(scan.rect.w), f64::from(scan.rect.h));
                offer::offered(words.unwrap_or_default(), &scan.cards.ranked, w, h)
            }
        };
        if let Some(now) = shown.update(found) {
            eprintln!(
                "[overlay] cartas oferecidas: {:?}",
                now.iter()
                    .map(|o| (o.place, o.name.as_str()))
                    .collect::<Vec<_>>()
            );
            let _ = app.emit_to(LABEL, "overlay-offered", now);
        }
        std::thread::sleep(if shown.is_empty() { IDLE } else { SHOWING });
    }
    let _ = app.emit_to(LABEL, "overlay-offered", Vec::<Offered>::new());
}

#[cfg(not(windows))]
fn scan_offers(_app: &AppHandle, _st: &OverlayState, _session: u32, _locale: &str) {}

/// Seu campeão na partida e o perfil da sua build agora, se faltam as cartas dele ou se a build
/// mudou desde a última ordem.
fn cards_wanted(me: &Me, game: &Game, assets: &Assets) -> Option<(String, Option<Profile>)> {
    let p = me.find(game)?;
    let owned: Vec<i64> = p.items.iter().map(|(id, _)| *id).collect();
    // A build planejada é do campeão da seleção: se ele mudou, só vale o que está na mochila.
    let plan = me
        .alias
        .as_deref()
        .is_some_and(|a| a.eq_ignore_ascii_case(&p.alias))
        .then(|| me.plan(assets))
        .flatten();
    let build = Profile::of_game(&owned, plan, assets);
    let same =
        me.cards_of(&p.alias).is_some() && me.cards_build == build.as_ref().map(Profile::rounded);
    (!same).then(|| (p.alias.clone(), build))
}

/// Os feitiços inimigos clicáveis agora. `None` = desligado, no modo de ajuste (a janela recebe o
/// clique), fora do Summoner's Rift ou sem saber qual é o seu time.
fn board(
    game: &Game,
    me: &Me,
    assets: Option<&Assets>,
    settings: &OverlaySettings,
    rect: GameRect,
    edit: bool,
) -> Option<Board> {
    if !settings.enabled || !settings.spells || edit || game.map != RIFT_MAP {
        return None;
    }
    let my_team = me.find(game)?.team;
    let (_, enemies) = teams(game, my_team);
    Some(Board {
        rect,
        slots: enemy_spells::slots(&enemies, assets?, f64::from(rect.w), f64::from(rect.h)),
        time: game.time,
        at: Instant::now(),
        copy: settings.spells_copy,
    })
}

/// A janela no lugar do jogo: cria ou move só quando o lugar ou o modo de ajuste mudam, ou se ela
/// não existe (a criação falhou ou alguém a fechou).
fn ensure_window(
    app: &AppHandle,
    rect: GameRect,
    edit: bool,
    placed: &mut Option<(GameRect, bool)>,
) {
    let geometry = GameRect {
        foreground: false,
        ..rect
    };
    if *placed != Some((geometry, edit)) || app.get_webview_window(LABEL).is_none() {
        place_window(app, rect, edit);
        *placed = Some((geometry, edit));
    }
}

/// Começa a busca do scout (uma por partida; ela para sozinha quando a partida acaba). `false` = sem
/// o cliente: tenta de novo na próxima volta.
async fn start_scout(shared: &Arc<Shared>, st: &Arc<OverlayState>, session: u32) -> bool {
    let Some(lcu) = shared.lcu.read().await.clone() else {
        return false;
    };
    let alias = lock(&st.me).alias.clone();
    let assets = shared.assets.read().await.clone();
    let champion = alias.zip(assets).and_then(|(alias, assets)| {
        assets
            .champions
            .iter()
            .find(|(_, c)| c.alias.eq_ignore_ascii_case(&alias))
            .map(|(id, _)| *id)
    });
    let st = st.clone();
    let opgg = shared.settings.lock().await.overlay.opgg;
    tauri::async_runtime::spawn(async move {
        let running = || st.session.load(Ordering::SeqCst) == session;
        let with = |f: &mut dyn FnMut(&mut Scouting)| {
            let mut s = lock(&st.scout);
            // Conferido com a trava na mão: a partida seguinte zera o scout com ela.
            if running() {
                f(&mut s);
            }
        };
        scout::run(lcu, champion.unwrap_or(0), opgg, running, with).await;
    });
    true
}

/// As médias que a comparação ao vivo quer agora. `None` = desligada, fora das partidas normais do
/// Summoner's Rift, sem saber quem é você ou sem rota (personalizada, treino).
fn versus_wanted(me: &Me, game: &Game, settings: &OverlaySettings) -> Option<VersusKey> {
    if !settings.versus || game.map != RIFT_MAP || game.mode != RIFT_GAME_MODE {
        return None;
    }
    let p = me.find(game)?;
    Some(VersusKey {
        alias: p.alias.clone(),
        lane: versus::lane(&p.position)?,
        tier: settings.versus_tier.clone(),
    })
}

/// Busca as médias (uma requisição ao lolalytics por campeão, lane e elo, com o cache de sempre).
async fn fetch_versus(shared: &Shared, st: &OverlayState, session: u32, key: VersusKey) {
    let tier = match versus::TIERS.iter().find(|t| **t == key.tier) {
        Some(tier) => *tier,
        // "same" = o seu elo; "" = o seguinte.
        None => {
            // Só o número da fila: na flex vale o elo da flex.
            let queue = match shared.lcu.read().await.clone() {
                Some(lcu) => lcu.get("/lol-gameflow/v1/session").await.ok(),
                None => None,
            }
            .and_then(|s| s.pointer("/gameData/queue/id")?.as_i64())
            .unwrap_or(0);
            match key.tier.as_str() {
                "same" => crate::career::same_tier(shared, queue).await,
                _ => crate::career::next_tier(shared, queue).await,
            }
        }
    };
    let slug = crate::assets::lolalytics_slug(&key.alias);
    match averages::fetch(&shared.lola, &slug, key.lane, tier).await {
        Ok(Some(r)) => {
            let mut versus = lock(&st.versus);
            // A partida pode ter acabado durante a busca: a seguinte começa vazia.
            if st.session.load(Ordering::SeqCst) == session {
                *versus = Some((key, r));
            }
        }
        Ok(None) => eprintln!("[overlay] comparação: poucas partidas em {tier}"),
        Err(e) => eprintln!("[overlay] comparação: {e}"),
    }
}

/// O scout de agora para o quadro. `game` = a partida e o seu lado (não há no carregamento).
fn scout_view(
    st: &OverlayState,
    game: Option<(&Game, Team)>,
    assets: Option<&Assets>,
) -> Option<scout::View> {
    let alias = |id| assets?.champion(id).map(|c| c.alias.clone());
    lock(&st.scout).view(game, &alias)
}

/// Uma partida: até a fase sair de `GameStart`/`InProgress`/`Reconnect`.
async fn follow_game(
    app: &AppHandle,
    shared: &Arc<Shared>,
    st: &Arc<OverlayState>,
    http: &reqwest::Client,
) {
    // Nada da partida anterior: gráfico, tecla segurada, primeiro plano. O modo de ajuste aberto
    // antes da partida também sai: com ele a janela pega o mouse na tela toda e o clique não chega
    // ao jogo (na partida, ele só liga pela bandeja ou pelas configurações).
    st.edit.store(false, Ordering::Relaxed);
    lock(&st.history).clear();
    st.tab.store(false, Ordering::Relaxed);
    st.foreground.store(false, Ordering::Relaxed);
    *lock(&st.scan) = None;
    st.clear_board();
    lock(&st.spells).clear();
    *lock(&st.versus) = None;
    *lock(&st.grab) = Grab::default();
    let session = {
        let mut scout = lock(&st.scout);
        *scout = Scouting::default();
        st.session.fetch_add(1, Ordering::SeqCst).wrapping_add(1)
    };
    // Tecla do placar: lida a cada 30 ms em outra thread (o laço principal é de 1 s); com o placar
    // aberto, a cada 10 ms, para não perder o Alt+clique (só leitura: o jogo recebe o clique igual).
    {
        let (st, app) = (st.clone(), app.clone());
        let spawned = std::thread::Builder::new().spawn(move || {
            const LEFT_BUTTON: u32 = 0x01;
            const ALT: u32 = 0x12;
            let mut pressed = false;
            // Última escolha aplicada à janela (`None` = não sabida: o modo de ajuste mexe nela).
            let mut grabbing: Option<bool> = Some(false);
            while st.session.load(Ordering::SeqCst) == session {
                let down = st.foreground.load(Ordering::Relaxed)
                    && win::key_down(st.key.load(Ordering::Relaxed));
                if st.tab.swap(down, Ordering::Relaxed) != down {
                    let _ = app.emit_to(LABEL, "overlay-tab", down);
                }
                if st.editing() {
                    grabbing = None;
                } else {
                    let want = grabs_mouse(down, false, win::cursor(), &lock(&st.grab));
                    if grabbing != Some(want)
                        && let Some(w) = app.get_webview_window(LABEL)
                    {
                        let _ = w.set_ignore_cursor_events(!want);
                        grabbing = Some(want);
                        // A janela não é focável; se um clique a ativou mesmo assim, o jogo volta
                        // ao primeiro plano (só troca a janela ativa, nada de tecla ou clique).
                        if !want && is_overlay(win::foreground()) {
                            win::activate(win::game_window());
                        }
                    }
                }
                let was = std::mem::replace(&mut pressed, win::key_down(LEFT_BUTTON));
                let alt = win::key_down(ALT);
                if pressed
                    && !was
                    && (down || alt)
                    && let Some(note) = win::cursor().and_then(|p| st.click_note(p, down, alt))
                {
                    eprintln!("[overlay] {note}");
                }
                if down
                    && pressed
                    && !was
                    && alt
                    && let Some((x, y)) = win::cursor()
                    && let Some((views, text)) = st.mark_spell(x, y)
                {
                    let _ = app.emit_to(LABEL, "overlay-spells", views);
                    if text.is_some_and(|t| !win::copy(&t)) {
                        eprintln!("[overlay] feitiço: área de transferência ocupada");
                    }
                }
                std::thread::sleep(Duration::from_millis(if down { 10 } else { 30 }));
            }
        });
        if let Err(e) = spawned {
            eprintln!("[overlay] tecla do placar: thread não abriu ({e})");
        }
    }
    // Cartas oferecidas: a leitura da tela roda em outra thread, só quando há o que ler (`scan`).
    {
        let (st, app) = (st.clone(), app.clone());
        let locale = crate::i18n::Lang::current().locale;
        let client_locale = shared.settings.lock().await.client_locale.clone();
        // Os nomes na tela estão no idioma do cliente, que pode não ser o da janela.
        let locale = if client_locale.is_empty() {
            locale.to_string()
        } else {
            client_locale
        };
        let spawned =
            std::thread::Builder::new().spawn(move || scan_offers(&app, &st, session, &locale));
        if let Err(e) = spawned {
            eprintln!("[overlay] leitura das cartas: thread não abriu ({e})");
        }
    }
    let mut placed: Option<(GameRect, bool)> = None;
    let cfg_path = crate::lcu::game_cfg_path();
    let cfg = read_game_cfg(cfg_path.as_deref());
    let mut hud_cfg = cfg.hud;
    let (mut last_state, mut last_mode) = (String::new(), String::new());
    let mut last_state_frame = String::new();
    eprintln!("[overlay] partida: laço começou");
    note(&mut last_mode, &window_mode_note(&cfg));
    let mut ticks: u32 = 0;
    // Campeão, build e volta da última vez que pedimos as cartas (a base pode falhar: tenta de novo).
    let mut cards_asked: Option<(String, Option<[u8; 7]>, u32)> = None;
    // Médias pedidas por último e em que volta (a busca pode falhar: tenta de novo).
    let mut versus_asked: Option<(VersusKey, u32)> = None;
    // Scout: já pedido nesta partida; e se a API já respondeu (o carregamento acabou).
    let (mut scout_asked, mut started) = (false, false);
    // Foco e avisos de conquista: o seu progresso visto no começo da partida.
    let mut tracker = crate::progress::Live::new(crate::career::live_plan(shared).await);
    loop {
        if !in_game(&shared.snapshot.lock().await.phase) {
            break;
        }
        let settings = shared.settings.lock().await.overlay.clone();
        let edit = st.editing();
        st.key.store(settings.scoreboard_key, Ordering::Relaxed);
        if !settings.enabled && !edit {
            crate::web::sync(app, &settings, None, false);
            note(&mut last_state, "desligado nas configurações");
            *lock(&st.scan) = None;
            st.clear_board();
            if placed.take().is_some() {
                close_window(app);
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
            continue;
        }
        // O game.cfg muda quando você mexe nas opções do jogo: relê a cada 5 s.
        ticks = ticks.wrapping_add(1);
        if ticks.is_multiple_of(5) {
            let cfg = read_game_cfg(cfg_path.as_deref());
            hud_cfg = cfg.hud;
            note(&mut last_mode, &window_mode_note(&cfg));
        }
        if settings.enabled && settings.scout && !scout_asked {
            scout_asked = start_scout(shared, st, session).await;
        }
        let game = live::fetch(http).await.and_then(live::parse);
        started |= game.is_some();
        let (game, rect) = match (game, win::game_rect()) {
            (Some(game), Some(rect)) => (game, rect),
            (game, rect) => {
                note(
                    &mut last_state,
                    if game.is_none() {
                        "API da partida (127.0.0.1:2999) sem resposta: tela de carregamento?"
                    } else {
                        "janela \"League of Legends (TM) Client\" não achada (ou minimizada)"
                    },
                );
                st.foreground.store(false, Ordering::Relaxed);
                *lock(&st.scan) = None;
                st.clear_board();
                crate::web::sync(app, &settings, rect, edit);
                // Tela de carregamento: só o scout (a API da partida ainda não responde).
                let assets = shared.assets.read().await.clone();
                let loading = rect
                    .filter(|_| !started && settings.scout)
                    .and_then(|r| Some((r, scout_view(st, None, assets.as_deref())?)));
                let mut frame = Frame {
                    settings,
                    edit,
                    ..Default::default()
                };
                if let Some((r, view)) = loading {
                    lock(&st.grab).origin = (r.x, r.y);
                    ensure_window(app, r, edit, &mut placed);
                    frame.width = f64::from(r.w);
                    frame.height = f64::from(r.h);
                    frame.scale = hud::ui_scale(frame.width, frame.height);
                    frame.visible = r.foreground || edit;
                    frame.scout = Some(view);
                    frame.loading = true;
                }
                if placed.is_some() {
                    let _ = app.emit_to(LABEL, "overlay", &frame);
                    *lock(&LAST) = Some(frame);
                }
                tokio::time::sleep(Duration::from_secs(1)).await;
                continue;
            }
        };
        st.foreground.store(rect.foreground, Ordering::Relaxed);
        lock(&st.grab).origin = (rect.x, rect.y);
        ensure_window(app, rect, edit, &mut placed);
        crate::web::sync(app, &settings, Some(rect), edit);
        if (settings.cards || settings.offered)
            && game.mode == MAYHEM_GAME_MODE
            && let Some(assets) = shared.assets.read().await.clone()
            && let Some((alias, build)) = cards_wanted(&lock(&st.me), &game, &assets)
        {
            let key = build.as_ref().map(Profile::rounded);
            let again = cards_asked.as_ref().is_none_or(|(a, b, at)| {
                (a, b) != (&alias, &key) || ticks.wrapping_sub(*at) >= RETRY
            });
            if again {
                cards_asked = Some((alias.clone(), key, ticks));
                let (shared, st) = (shared.clone(), st.clone());
                tauri::async_runtime::spawn(async move {
                    if let Some(cards) =
                        crate::app::cards_for(&shared, &alias, build.as_ref()).await
                    {
                        st.set_game_cards(&alias, cards, key);
                    }
                });
            }
        }
        let assets = shared.assets.read().await.clone();
        let mut frame = {
            let me = lock(&st.me);
            let mayhem = settings.offered && rect.foreground && game.mode == MAYHEM_GAME_MODE;
            *lock(&st.scan) = me
                .find(&game)
                .filter(|_| mayhem)
                .and_then(|p| me.cards_of(&p.alias))
                .map(|cards| Scan {
                    rect,
                    cards: cards.clone(),
                });
            note(
                &mut last_state,
                &format!(
                    "jogo {}x{} em ({}, {}), em primeiro plano: {}; você: {}",
                    rect.w,
                    rect.h,
                    rect.x,
                    rect.y,
                    rect.foreground,
                    match me.find(&game) {
                        Some(p) => p.alias.clone(),
                        None => format!(
                            "NÃO achado (campeão da seleção: {}; {} jogadores; habilidades: {:?})",
                            me.alias.as_deref().unwrap_or("nenhum"),
                            game.players.len(),
                            game.ability_ids
                        ),
                    }
                ),
            );
            build_frame(
                &Inputs {
                    game: &game,
                    me: &me,
                    assets: assets.as_deref(),
                    hud: hud_cfg,
                    settings: &settings,
                    w: f64::from(rect.w),
                    h: f64::from(rect.h),
                },
                &mut lock(&st.history),
            )
        };
        let board = {
            let me = lock(&st.me);
            board(&game, &me, assets.as_deref(), &settings, rect, edit)
        };
        match board {
            Some(b) => frame.spells = st.set_board(b),
            None => st.clear_board(),
        }
        if settings.scout && game.map == RIFT_MAP {
            let mine = lock(&st.me).find(&game).map(|p| p.team);
            frame.scout = scout_view(st, mine.map(|t| (&game, t)), assets.as_deref());
        }
        let wanted = versus_wanted(&lock(&st.me), &game, &settings);
        if let Some(key) = wanted {
            let ready = lock(&st.versus).clone().filter(|(k, _)| *k == key);
            if let Some((_, reference)) = ready {
                let me = lock(&st.me);
                frame.versus = me
                    .find(&game)
                    .and_then(|p| versus::live_view(p, game.time, &reference));
            } else if versus_asked
                .as_ref()
                .is_none_or(|(k, at)| *k != key || ticks.wrapping_sub(*at) >= RETRY)
            {
                versus_asked = Some((key.clone(), ticks));
                let (shared, st) = (shared.clone(), st.clone());
                tauri::async_runtime::spawn(async move {
                    fetch_versus(&shared, &st, session, key).await;
                });
            }
        }
        if !settings.spells {
            lock(&st.spells).clear();
        }
        // Foco e conquistas: só no Rift contra jogadores, só com números seus. O laço anda mesmo
        // com a opção desligada (ligar no meio da partida não inventa o que já passou).
        if game.map == RIFT_MAP && game.mode == RIFT_GAME_MODE {
            let me = lock(&st.me);
            if let Some(p) = me.find(&game) {
                let foe = game.players.iter().find(|x| {
                    x.team != p.team && !p.position.is_empty() && x.position == p.position
                });
                let (goal, toast) = tracker.tick(&crate::progress::LiveInput {
                    time: game.time,
                    me: p,
                    team: game.players.iter().filter(|x| x.team == p.team).collect(),
                    foe,
                    health: game.health,
                    first_blood: game.events.iter().any(|e| e.name == "FirstBlood"),
                    gold: game.gold,
                });
                if settings.goals {
                    frame.goal = goal;
                    frame.toast = toast;
                }
            }
        }
        // No ajuste, o aviso de exemplo mostra onde ele aparece.
        if edit && settings.goals && frame.toast.is_none() {
            frame.toast = Some(crate::progress::preview().1);
        }
        note(
            &mut last_state_frame,
            &format!(
                "quadro: inibidores {:?}, próximo item {:?}, cartas {:?}, build {:?}, feitiços {:?}",
                frame
                    .inhibitors
                    .iter()
                    .map(|t| (t.ally, t.x.round(), t.y.round()))
                    .collect::<Vec<_>>(),
                frame.next_item.as_ref().map(|n| n.id),
                frame.cards.as_ref().map(|c| c.champion_id),
                frame.cards.as_ref().and_then(|c| c.style),
                lock(&st.board).as_ref().map(|b| {
                    b.slots
                        .iter()
                        .map(|s| (s.alias.clone(), s.spell, s.icon.x.round(), s.icon.y.round()))
                        .collect::<Vec<_>>()
                })
            ),
        );
        frame.edit = edit;
        frame.visible = rect.foreground || edit;
        frame.tab = st.tab.load(Ordering::Relaxed) || edit;
        let _ = app.emit_to(LABEL, "overlay", &frame);
        *lock(&LAST) = Some(frame);
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}

/// Só nos testes de fora do módulo: o campeão e a ordem de compra guardados pela importação.
#[cfg(test)]
impl OverlayState {
    pub(crate) fn path_of(&self) -> (Option<String>, Vec<i64>) {
        let me = lock(&self.me);
        (me.alias.clone(), me.path.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::Named;
    use crate::live::Event;
    use std::collections::HashMap;

    fn item(price: u32, from: &[i64], cats: &[&str]) -> Named {
        Named {
            name: String::new(),
            icon: String::new(),
            categories: cats.iter().map(|c| c.to_string()).collect(),
            price,
            from: from.to_vec(),
            special: 0,
            cooldown: 0,
        }
    }

    /// Itens inventados com a estrutura do `items.json` (preço total e componentes).
    fn assets() -> Assets {
        let mut items = HashMap::new();
        items.insert(1036, item(350, &[], &[])); // espada longa
        items.insert(1037, item(875, &[], &[])); // picareta
        items.insert(3133, item(1100, &[1036, 1036], &[])); // martelo: 400 de receita
        items.insert(3071, item(3000, &[3133, 1037], &[])); // final: 1025 de receita
        items.insert(2003, item(50, &[], &["Consumable"]));
        items.insert(3340, item(0, &[], &["Trinket"]));
        items.insert(1001, item(300, &[], &["Boots"]));
        Assets {
            items,
            ..Default::default()
        }
    }

    fn player(alias: &str, team: Team, pos: &str, items: &[i64], cs: u32) -> Player {
        Player {
            alias: alias.into(),
            team,
            position: pos.into(),
            items: items.iter().map(|i| (*i, 1)).collect(),
            cs,
            kills: 0,
            deaths: 0,
            assists: 0,
            ward_score: 0.0,
            dead: false,
            spells: Default::default(),
            hidden: false,
            level: 1,
        }
    }

    fn game(players: Vec<Player>, events: Vec<Event>, time: f64) -> Game {
        Game {
            time,
            map: 11,
            mode: "CLASSIC".into(),
            gold: 1500.0,
            health: None,
            ability_ids: Vec::new(),
            abilities: None,
            level: None,
            players,
            events,
        }
    }

    #[test]
    fn tab_grabs_the_mouse_only_over_a_widget() {
        let grab = Grab {
            boxes: vec![HitBox {
                x: 100.0,
                y: 50.0,
                w: 80.0,
                h: 40.0,
            }],
            dragging: false,
            origin: (1000, 200),
        };
        // Em cima da janelinha (a janela do overlay começa em 1000, 200).
        assert!(grabs_mouse(true, false, Some((1100, 250)), &grab));
        assert!(grabs_mouse(true, false, Some((1179, 289)), &grab));
        // Fora dela o clique vai para o jogo.
        assert!(!grabs_mouse(true, false, Some((1180, 250)), &grab));
        assert!(!grabs_mouse(true, false, Some((150, 100)), &grab));
        assert!(!grabs_mouse(true, false, None, &grab));
        // Sem a tecla, nunca; no modo de ajuste a janela toda já aceita o mouse.
        assert!(!grabs_mouse(false, false, Some((1100, 250)), &grab));
        assert!(!grabs_mouse(true, true, Some((1100, 250)), &grab));
        // Arrastando, o cursor pode sair da caixa; soltar a tecla solta a janelinha.
        let dragging = Grab {
            dragging: true,
            ..grab
        };
        assert!(grabs_mouse(true, false, Some((0, 0)), &dragging));
        assert!(!grabs_mouse(false, false, Some((1100, 250)), &dragging));
    }

    #[test]
    fn finds_me_by_locked_champion_or_by_ability_ids() {
        let mut g = game(
            vec![
                player("Vi", Team::Order, "JUNGLE", &[], 0),
                player("Viego", Team::Chaos, "JUNGLE", &[], 0),
                player("Chogath", Team::Order, "TOP", &[], 0),
            ],
            vec![],
            300.0,
        );
        // Campeão da seleção vence.
        assert_eq!(find_me(&g, Some("chogath"), None).unwrap().alias, "Chogath");
        // Sem seleção e sem habilidades: ninguém.
        assert!(find_me(&g, None, None).is_none());
        // "ViegoQ" começa com "Vi" e com "Viego": vale o mais comprido.
        g.ability_ids = vec!["ViegoQ".into(), "ViegoPassive".into()];
        assert_eq!(find_me(&g, None, None).unwrap().alias, "Viego");
        // Campeão da seleção que não está na partida: cai nas habilidades.
        assert_eq!(find_me(&g, Some("Lux"), None).unwrap().alias, "Viego");
        g.ability_ids = vec!["ViQ".into()];
        assert_eq!(find_me(&g, None, None).unwrap().alias, "Vi");
        // Id que não começa com nenhum alias: ninguém.
        g.ability_ids = vec!["PowerBall".into()];
        assert!(find_me(&g, None, None).is_none());
    }

    #[test]
    fn same_champion_on_both_sides_breaks_the_tie_by_side_then_level() {
        let mut g = game(
            vec![
                player("Ahri", Team::Order, "MIDDLE", &[], 50),
                player("Lux", Team::Order, "UTILITY", &[], 10),
                player("Ahri", Team::Chaos, "MIDDLE", &[], 120),
            ],
            vec![],
            600.0,
        );
        let cs = |g: &Game, alias, side| find_me(g, alias, side).map(|p| p.cs);
        // Pelo seu lado (sessão do gameflow), pelo campeão travado ou pelas habilidades.
        assert_eq!(cs(&g, Some("Ahri"), Some(Team::Chaos)), Some(120));
        assert_eq!(cs(&g, Some("ahri"), Some(Team::Order)), Some(50));
        g.ability_ids = vec!["AhriQ".into()];
        assert_eq!(cs(&g, None, Some(Team::Chaos)), Some(120));
        // Sem o lado e com o mesmo nível: ninguém (nunca o primeiro da lista).
        assert_eq!(cs(&g, Some("Ahri"), None), None);
        assert_eq!(cs(&g, None, None), None);
        // O nível desempata quando o lado não veio.
        g.players[2].level = 3;
        g.level = Some(3);
        assert_eq!(cs(&g, Some("Ahri"), None), Some(120));
        // Lado que não tem o campeão não tira o único candidato.
        assert_eq!(cs(&g, Some("Lux"), Some(Team::Chaos)), Some(10));
        // Nível que ninguém tem é ignorado; lado e nível juntos.
        g.level = Some(9);
        assert_eq!(cs(&g, Some("Ahri"), None), None);
        assert_eq!(cs(&g, Some("Ahri"), Some(Team::Order)), Some(50));
    }

    #[test]
    fn build_path_only_belongs_to_its_champion() {
        let st = OverlayState::default();
        st.set_path(Some("Chogath".into()), vec![3068], Vec::new());
        // Mesmo campeão (a seleção manda de novo a cada segundo): a ordem de compra fica.
        st.set_champion(Some("Chogath".into()));
        st.set_champion(None);
        assert_eq!(lock(&st.me).path, vec![3068]);
        // Outro campeão (partida seguinte sem importação, ou troca): a do anterior sai.
        st.set_champion(Some("Viego".into()));
        let me = lock(&st.me);
        assert_eq!(me.alias.as_deref(), Some("Viego"));
        assert!(me.path.is_empty());
    }

    /// Seleção nova com o mesmo campeão: o lembrete não usa o build da partida anterior.
    #[test]
    fn new_selection_forgets_the_previous_build() {
        let st = OverlayState::default();
        st.set_champion(Some("Chogath".into()));
        st.set_path(Some("Chogath".into()), vec![3068], Vec::new());
        st.set_shown_path("Chogath", vec![3089]);
        st.new_selection();
        st.set_champion(Some("Chogath".into()));
        {
            let me = lock(&st.me);
            assert!(me.path.is_empty());
            assert!(me.shown_path.is_empty());
        }
        // Importar (e a busca) nesta seleção preenche de novo.
        st.set_path(Some("Chogath".into()), vec![3071], Vec::new());
        st.set_shown_path("Chogath", vec![3153]);
        st.set_champion(Some("Chogath".into()));
        let me = lock(&st.me);
        assert_eq!(me.path, vec![3071]);
        assert_eq!(me.shown_path, vec![3153]);
    }

    /// O app perdeu a escolha da partida nova e um inimigo joga o seu campeão da anterior: ele não
    /// passa por você; você é achado pelas habilidades.
    #[test]
    fn new_selection_forgets_the_champion() {
        let st = OverlayState::default();
        st.set_champion(Some("Ahri".into()));
        let mut g = game(
            vec![
                player("Ahri", Team::Chaos, "MIDDLE", &[], 120),
                player("Lux", Team::Order, "UTILITY", &[], 10),
            ],
            vec![],
            600.0,
        );
        g.ability_ids = vec!["LuxQ".into(), "LuxPassive".into()];
        // Mesma partida (reconectar não passa pela seleção): continua o campeão guardado.
        assert_eq!(lock(&st.me).find(&g).map(|p| p.cs), Some(120));
        st.new_selection();
        assert!(lock(&st.me).alias.is_none());
        assert_eq!(lock(&st.me).find(&g).map(|p| p.alias.as_str()), Some("Lux"));
        // A escolha desta seleção volta a valer.
        st.set_champion(Some("Lux".into()));
        assert_eq!(lock(&st.me).find(&g).map(|p| p.cs), Some(10));
    }

    #[test]
    fn remaining_cost_discounts_owned_components() {
        let a = assets();
        assert_eq!(remaining_cost(3071, &[], &a), 3000);
        // Com o martelo: falta a receita (1025) + a picareta (875).
        assert_eq!(remaining_cost(3071, &[3133], &a), 1900);
        // Com uma espada longa: 3000 − 350.
        assert_eq!(remaining_cost(3071, &[1036], &a), 2650);
        // Duas espadas e a picareta: 1025 + 400.
        assert_eq!(remaining_cost(3071, &[1036, 1036, 1037], &a), 1425);
        // Item sem componentes: o preço cheio.
        assert_eq!(remaining_cost(1037, &[1037], &a), 875);
    }

    #[test]
    fn next_item_only_when_gold_is_enough() {
        let a = assets();
        let me = player("Chogath", Team::Order, "JUNGLE", &[1001, 3133], 80);
        let path = [1001, 3071, 1037];
        // Botas já tem; o próximo é o 3071, faltando 1900. Sem ouro para ele, a picareta que
        // falta (`next_item_suggests_best_affordable_component`); sem ouro nem para ela, nada.
        assert_eq!(next_item(&path, &me, 874.0, &a), None);
        assert_eq!(
            next_item(&path, &me, 1899.0, &a).and_then(|n| n.part),
            Some(1037)
        );
        assert_eq!(
            next_item(&path, &me, 1900.0, &a),
            Some(NextItem {
                id: 3071,
                cost: 1900,
                part: None,
            })
        );
        // Build completo: nada.
        let done = player("Chogath", Team::Order, "JUNGLE", &[1001, 3071, 1037], 80);
        assert_eq!(next_item(&path, &done, 9999.0, &a), None);
    }

    /// O retorno comum (1.100 a 1.500 de ouro) contra um item de 3.000: o componente mais caro que
    /// o ouro compra, com o item do build junto.
    #[test]
    fn no_component_before_the_first_item() {
        let a = assets();
        // Na fonte: mochila vazia, ou só berloque e poção. O ouro é do item de início.
        for bag in [&[][..], &[3340, 2003][..]] {
            let me = player("Chogath", Team::Order, "TOP", bag, 0);
            assert_eq!(next_item(&[3071], &me, 500.0, &a), None);
            // O item inteiro continua aparecendo se o ouro der.
            assert!(next_item(&[3071], &me, 3000.0, &a).is_some());
        }
        // Com o primeiro item comprado, o componente aparece.
        let me = player("Chogath", Team::Order, "TOP", &[1001, 3340], 0);
        assert_eq!(
            next_item(&[3071], &me, 500.0, &a).map(|n| n.part),
            Some(Some(1036))
        );
    }

    #[test]
    fn next_item_suggests_best_affordable_component() {
        let a = assets();
        // Já com um item (as botas simples não entram no 3071): o componente vale.
        let me = player("Chogath", Team::Order, "TOP", &[1001], 0);
        let next = |gold: f64| next_item(&[3071], &me, gold, &a).map(|n| (n.id, n.part, n.cost));
        // Martelo (1.100) é a parte mais cara que dá.
        assert_eq!(next(1300.0), Some((3071, Some(3133), 1100)));
        // Sem o martelo: a picareta (875) vence a espada longa de dentro do martelo.
        assert_eq!(next(900.0), Some((3071, Some(1037), 875)));
        // Só a espada longa (parte da parte) cabe.
        assert_eq!(next(400.0), Some((3071, Some(1036), 350)));
        // O item todo dá: ele, sem parte.
        assert_eq!(next(3000.0), Some((3071, None, 3000)));
        // Com uma espada longa, o martelo custa 750: dá com 800 e vence a picareta.
        let me = player("Chogath", Team::Order, "TOP", &[1036], 0);
        assert_eq!(
            next_item(&[3071], &me, 800.0, &a).map(|n| (n.part, n.cost)),
            Some((Some(3133), 750))
        );
    }

    #[test]
    fn owned_component_counted_once() {
        let a = assets();
        // Uma espada longa na mochila e o martelo pede duas: a segunda continua faltando.
        let me = player("Chogath", Team::Order, "TOP", &[1036], 0);
        assert_eq!(
            next_item(&[3071], &me, 400.0, &a).map(|n| (n.part, n.cost)),
            Some((Some(1036), 350))
        );
        // Com o martelo, as espadas de dentro dele não aparecem; falta só a picareta.
        let me = player("Chogath", Team::Order, "TOP", &[3133], 0);
        let parts = missing_parts(3071, &mut vec![3133], &a, 0);
        assert_eq!(parts, vec![(1037, 875)]);
        assert_eq!(
            next_item(&[3071], &me, 1000.0, &a).map(|n| n.part),
            Some(Some(1037))
        );
        // Duas espadas: o martelo sai pela receita (400), e nenhuma espada é sugerida de novo.
        let parts = missing_parts(3071, &mut vec![1036, 1036], &a, 0);
        assert_eq!(parts, vec![(3133, 400), (1037, 875)]);
    }

    #[test]
    fn nothing_when_no_component_affordable() {
        let a = assets();
        let me = player("Chogath", Team::Order, "TOP", &[], 0);
        assert_eq!(next_item(&[3071], &me, 349.0, &a), None);
        // Item sem componentes que não dá: nada (não há parte para sugerir).
        assert_eq!(next_item(&[1037], &me, 874.0, &a), None);
    }

    #[test]
    fn full_inventory_takes_no_loose_component() {
        let a = assets();
        // Seis casas ocupadas (o berloque e a poção empilhada contam como as casas que ocupam).
        let six = [2003, 1001, 1037, 1037, 1037, 1037];
        let mut bag: Vec<i64> = six.to_vec();
        bag.push(3340);
        let me = player("Chogath", Team::Order, "TOP", &bag, 0);
        // O item inteiro aparece mesmo com a mochila cheia (como antes do componente existir).
        assert_eq!(
            next_item(&[3133], &me, 9999.0, &a).map(|n| (n.id, n.part)),
            Some((3133, None))
        );
        // O 3071 junta uma picareta: ele aparece; e, sem ouro para ele, só a parte que também
        // junta algo da mochila (nenhuma: o martelo não usa a picareta).
        assert_eq!(
            next_item(&[3071], &me, 9999.0, &a).map(|n| (n.id, n.part, n.cost)),
            Some((3071, None, 2125))
        );
        assert_eq!(next_item(&[3071], &me, 2000.0, &a), None);
        // Uma casa livre (sem a poção): volta a sugerir a parte.
        let me = player("Chogath", Team::Order, "TOP", &six[1..], 0);
        assert_eq!(
            next_item(&[3133], &me, 9999.0, &a).map(|n| n.id),
            Some(3133)
        );
        assert_eq!(
            next_item(&[3071], &me, 2000.0, &a).map(|n| n.part),
            Some(Some(3133))
        );
    }

    #[test]
    fn reminder_follows_the_build_being_bought() {
        let a = assets();
        let st = OverlayState::default();
        // Escolhida: botas › 3071; outra build do conjunto: botas › 1037.
        st.set_path(Some("Chogath".into()), vec![1001, 3071], vec![1001, 1037]);
        let me = lock(&st.me);
        let bag = |items: &[i64]| player("Chogath", Team::Order, "JUNGLE", items, 80);
        // Só as botas (das duas): fica na escolhida.
        assert_eq!(me.active_path(&bag(&[1001]), &a), [1001, 3071]);
        // Comprou o item da outra build: o lembrete passa para ela.
        assert_eq!(me.active_path(&bag(&[1001, 1037]), &a), [1001, 1037]);
        // Um de cada: empate, volta para a escolhida.
        assert_eq!(me.active_path(&bag(&[1037, 3071]), &a), [1001, 3071]);
        drop(me);
        // Escolher na janela durante a partida prende a build (sem a troca pela mochila).
        st.choose_path("Chogath", vec![1001, 1037]);
        st.choose_path("Ahri", vec![9999]);
        let me = lock(&st.me);
        assert_eq!(me.active_path(&bag(&[3071]), &a), [1001, 1037]);
    }

    /// Itens que não se compram, com a estrutura do `items.json` do cliente (conferida em
    /// 2026-11-27): o do suporte sai por missão, a bota de nível 3 é de graça a partir da de nível 2
    /// (mesmo preço total) e a Muramana vem sozinha da Manamune (`specialRecipe`).
    fn upgrade_assets() -> Assets {
        let mut a = assets();
        let mut special = |id, price, from: &[i64], special| {
            let mut i = item(price, from, &[]);
            i.special = special;
            a.items.insert(id, i);
        };
        special(3865, 400, &[], 0); // World Atlas (o que se compra)
        special(3866, 400, &[], 3865); // Runic Compass
        special(3867, 400, &[], 3866); // Bounty of Worlds
        special(3877, 400, &[3867], 0); // Bloodsong: preço 0 a partir do Bounty
        special(3006, 1100, &[1001], 0); // bota de nível 2
        special(3172, 1100, &[3006], 0); // bota de nível 3
        special(3004, 2900, &[1037], 0); // "Manamune" (inventada sobre a picareta)
        special(3042, 2900, &[], 3004); // "Muramana"
        a
    }

    #[test]
    fn item_root_follows_upgrades_you_never_buy() {
        let a = upgrade_assets();
        assert_eq!(a.item_root(3877), 3865);
        assert_eq!(a.item_root(3867), 3865);
        assert_eq!(a.item_root(3172), 3006);
        assert_eq!(a.item_root(3042), 3004);
        // Itens comuns (e desconhecidos) ficam como estão.
        assert_eq!(a.item_root(3071), 3071);
        assert_eq!(a.item_root(3006), 3006);
        assert_eq!(a.item_root(99999), 99999);
    }

    #[test]
    fn next_item_skips_the_boots_when_another_pair_was_bought() {
        let mut a = assets();
        let boots = ["Boots"];
        a.items.insert(3006, item(1100, &[1001], &boots));
        a.items.insert(3111, item(1250, &[1001], &boots));
        a.items.insert(3173, item(1250, &[3111], &boots)); // nível 3 da 3111
        a.items.insert(2422, item(300, &[], &boots)); // Botas Levemente Mágicas
        a.items.insert(223111, item(500, &[], &boots)); // sem componentes (Arena)
        let path = [3006, 3071];
        let next = |owned: &[i64]| {
            let me = player("Jinx", Team::Order, "BOTTOM", owned, 0);
            next_item(&path, &me, 5000.0, &a).map(|n| (n.id, n.cost))
        };
        // sem bota, ou só com a simples: a do build (descontando a simples)
        assert_eq!(next(&[]), Some((3006, 1100)));
        assert_eq!(next(&[1001]), Some((3006, 800)));
        assert_eq!(next(&[2422]), Some((3006, 1100)));
        // outra bota completa, de qualquer nível: pula para o próximo item
        for other in [3111, 3173, 223111] {
            assert_eq!(next(&[other]), Some((3071, 3000)), "com {other}");
        }
        assert_eq!(next(&[3006]), Some((3071, 3000)));
        assert_eq!(next(&[3111, 3071]), None);
    }

    #[test]
    fn next_item_skips_quest_upgrades() {
        let a = upgrade_assets();
        let path = [3877, 3172, 3071];
        // Sem o item do suporte: o lembrete é o World Atlas (o Bloodsong não se compra).
        let me = player("Lulu", Team::Order, "UTILITY", &[], 0);
        assert_eq!(
            next_item(&path, &me, 500.0, &a),
            Some(NextItem {
                id: 3865,
                cost: 400,
                part: None,
            })
        );
        // Com o Atlas (ou o Compass, no meio da missão): o próximo é a bota de nível 2. Antes o
        // Bloodsong ficava no lembrete por 400 até a missão acabar.
        for quest in [3865, 3866, 3867, 3877] {
            let me = player("Lulu", Team::Order, "UTILITY", &[quest], 0);
            assert_eq!(
                next_item(&path, &me, 1100.0, &a),
                Some(NextItem {
                    id: 3006,
                    cost: 1100,
                    part: None,
                }),
                "com {quest}"
            );
        }
        // Com a bota de nível 2, a de nível 3 não trava o lembrete (custava 0 e parava tudo).
        let me = player("Lulu", Team::Order, "UTILITY", &[3865, 3006], 0);
        assert_eq!(
            next_item(&path, &me, 3000.0, &a),
            Some(NextItem {
                id: 3071,
                cost: 3000,
                part: None,
            })
        );
        // Muramana no build com a Manamune na mochila: já tem.
        let me = player("Ezreal", Team::Order, "BOTTOM", &[3004], 0);
        assert_eq!(next_item(&[3042], &me, 9999.0, &a), None);
    }

    #[test]
    fn items_value_skips_consumables_and_trinkets() {
        let a = assets();
        assert_eq!(items_value(&[(3071, 1), (2003, 2), (3340, 1)], &a), 3000);
        assert_eq!(items_value(&[(9999, 1)], &a), 0);
    }

    #[test]
    fn lane_diffs_pair_rows_by_position_and_point_to_the_leader() {
        let a = assets();
        // Inimigos fora de ordem na API: a posição manda.
        let g = game(
            vec![
                player("A", Team::Chaos, "JUNGLE", &[3071], 0),
                player("B", Team::Order, "TOP", &[1036], 0),
                player("C", Team::Order, "JUNGLE", &[3133], 0),
                player("D", Team::Chaos, "TOP", &[1037], 0),
                player("E", Team::Order, "MIDDLE", &[1037], 0),
                player("F", Team::Chaos, "MIDDLE", &[1037], 0),
                player("G", Team::Order, "BOTTOM", &[], 0),
                player("H", Team::Chaos, "BOTTOM", &[], 0),
                player("I", Team::Order, "UTILITY", &[], 0),
                player("J", Team::Chaos, "UTILITY", &[], 0),
            ],
            vec![],
            600.0,
        );
        let d = lane_diffs(&g, Team::Order, &a, 1920.0, 1080.0);
        // Topo: 350 × 875 → inimigo +525. Selva: 1100 × 3000 → inimigo +1900. Meio igual: sem seta.
        assert_eq!(d.len(), 2);
        assert_eq!((d[0].gold, d[0].ally_ahead), (525, false));
        assert_eq!((d[1].gold, d[1].ally_ahead), (1900, false));
        assert_eq!(
            (d[1].x, d[1].y),
            hud::scoreboard_row_center(1, 1920.0, 1080.0)
        );
        // Do outro lado da partida, as setas viram.
        let d = lane_diffs(&g, Team::Chaos, &a, 1920.0, 1080.0);
        assert!(d.iter().all(|l| l.ally_ahead));
        assert_eq!(team_diff(&g, Team::Chaos, &a), 1900.0 + 525.0);
    }

    #[test]
    fn inhibitor_timers_follow_kill_and_respawn_events() {
        let ev = |name: &str, t: f64, target: &str| Event {
            name: name.into(),
            time: t,
            target: Some(target.into()),
            dragon: None,
        };
        let mm = hud::minimap(1920.0, 1080.0, &HudConfig::default());
        let g = game(
            vec![],
            vec![
                ev("InhibKilled", 1500.0, "Barracks_T2_C1"),
                ev("InhibKilled", 1000.0, "Barracks_T1_L1"),
                ev("InhibRespawned", 1300.0, "Barracks_T1_L1"),
                ev("TurretKilled", 900.0, "Turret_T1_L_03_A"),
            ],
            1560.0,
        );
        let t = inhib_timers(&g, Team::Order, &mm);
        assert_eq!(t.len(), 1);
        assert_eq!(t[0].seconds, 240.0);
        assert!(!t[0].ally);
        // Inibidor do meio vermelho: canto de cima à direita do minimapa.
        assert!(t[0].x > mm.x + mm.w * 0.7 && t[0].y < mm.y + mm.h * 0.3);
        // Depois dos 5 min, some.
        let later = Game { time: 1800.0, ..g };
        assert!(inhib_timers(&later, Team::Order, &mm).is_empty());
        assert_eq!(parse_barracks("Barracks_T1_R1"), Some((Team::Order, 'R')));
        // Formato atual (partida de 2026-11-27).
        assert_eq!(
            parse_barracks("Inhib_TChaos_L1_P1_1931666598_0"),
            Some((Team::Chaos, 'C'))
        );
        assert_eq!(
            parse_barracks("Inhib_TOrder_L1_P1_1_0"),
            Some((Team::Order, 'C'))
        );
        // L0 = robô (as torres da direita do minimapa sumiram), então L2 = topo.
        assert_eq!(
            parse_barracks("Inhib_TChaos_L0_P1_2116220407_0"),
            Some((Team::Chaos, 'R'))
        );
        assert_eq!(
            parse_barracks("Inhib_TOrder_L2_P1_1_0"),
            Some((Team::Order, 'L'))
        );
        assert_eq!(parse_barracks("Inhib_TNeutral_L1_P1_1_0"), None);
        assert_eq!(parse_barracks("Turret_TChaos_L1_P3_2254202041_0"), None);
        assert_eq!(parse_barracks("Turret_T1_L_03_A"), None);
    }

    #[test]
    fn history_keeps_one_point_every_ten_seconds_and_resets() {
        let mut h = GoldHistory::default();
        h.push(0.0, 0.0);
        h.push(4.0, 10.0);
        h.push(10.0, 50.0);
        assert_eq!(
            h.with_now(12.0, 60.0),
            vec![(0.0, 0.0), (10.0, 50.0), (12.0, 60.0)]
        );
        // Tempo voltou: partida nova.
        h.push(3.0, 5.0);
        assert_eq!(h.with_now(3.0, 5.0), vec![(3.0, 5.0)]);
    }

    #[test]
    fn aram_shows_the_cards_and_hides_what_needs_lanes() {
        let a = assets();
        let mut g = game(
            vec![
                player("Vex", Team::Chaos, "", &[1001], 90),
                player("Viego", Team::Order, "", &[3071], 100),
            ],
            vec![],
            600.0,
        );
        g.map = 12;
        g.mode = "KIWI".into();
        let cards = Arc::new(crate::mayhem::tests::rank(7));
        let st = OverlayState::default();
        st.set_champion(Some("Vex".into()));
        // olhar outro campeão na janela não troca as cartas do seu
        st.set_cards("Viego", cards.clone());
        assert!(lock(&st.me).cards.is_none());
        st.set_cards("Vex", cards.clone());
        let settings = OverlaySettings::default();
        let off = OverlaySettings {
            cards: false,
            ..settings.clone()
        };
        let frame = |g: &Game, settings: &OverlaySettings| {
            build_frame(
                &Inputs {
                    game: g,
                    me: &lock(&st.me),
                    assets: Some(&a),
                    hud: HudConfig::default(),
                    settings,
                    w: 1920.0,
                    h: 1080.0,
                },
                &mut GoldHistory::default(),
            )
        };
        let f = frame(&g, &settings);
        assert_eq!(f.cards, Some(cards));
        assert!(f.cs.is_none() && f.lanes.is_empty() && f.inhibitors.is_empty());
        assert!(f.graph.is_some());
        assert!(frame(&g, &off).cards.is_none());
        // no ARAM comum, nunca; trocou de campeão ou começou outra seleção, também não
        g.mode = "ARAM".into();
        assert!(frame(&g, &settings).cards.is_none());
        g.mode = "KIWI".into();
        st.set_champion(Some("Viego".into()));
        assert!(frame(&g, &settings).cards.is_none());
        st.set_cards("Viego", Arc::new(crate::mayhem::tests::rank(8)));
        assert!(frame(&g, &settings).cards.is_some());
        st.new_selection();
        assert!(frame(&g, &settings).cards.is_none());
        // o app não viu a troca: as cartas são do campeão que a partida mostra (sem o campeão
        // da seleção, você é achado pelas suas habilidades)
        g.ability_ids = vec!["ViegoQ".into()];
        st.set_game_cards("Viego", Arc::new(crate::mayhem::tests::rank(8)), None);
        assert!(frame(&g, &settings).cards.is_some());
        st.set_game_cards("Pyke", Arc::new(crate::mayhem::tests::rank(8)), None);
        assert!(frame(&g, &settings).cards.is_none());
    }

    /// As médias são do seu campeão, na sua rota e no elo escolhido; fora do Rift, nada.
    #[test]
    fn versus_wants_the_averages_of_my_lane() {
        let me = Me {
            alias: Some("Chogath".into()),
            ..Default::default()
        };
        let rift = |position: &str| {
            let mut g = game(
                vec![player("Chogath", Team::Order, position, &[], 40)],
                vec![],
                600.0,
            );
            g.mode = RIFT_GAME_MODE.into();
            g
        };
        let on = OverlaySettings {
            versus_tier: "diamond".into(),
            ..OverlaySettings::default()
        };
        let key = versus_wanted(&me, &rift("JUNGLE"), &on).unwrap();
        assert_eq!(
            (key.alias.as_str(), key.lane, key.tier.as_str()),
            ("Chogath", "jungle", "diamond")
        );
        let off = OverlaySettings {
            versus: false,
            ..on.clone()
        };
        assert!(versus_wanted(&me, &rift("JUNGLE"), &off).is_none());
        // Treino e personalizada não têm rota; URF e ARAM têm outro ritmo.
        assert!(versus_wanted(&me, &rift("NONE"), &on).is_none());
        let urf = Game {
            mode: "URF".into(),
            ..rift("JUNGLE")
        };
        assert!(versus_wanted(&me, &urf, &on).is_none());
        let aram = Game {
            map: ARAM_MAP,
            ..rift("JUNGLE")
        };
        assert!(versus_wanted(&me, &aram, &on).is_none());
        assert!(versus_wanted(&Me::default(), &rift("JUNGLE"), &on).is_none());
    }

    /// As cartas são pedidas de novo quando a build muda, não a cada volta.
    #[test]
    fn cards_follow_the_build_in_the_game() {
        let mut a = assets();
        a.items.insert(3089, item(3500, &[], &["SpellDamage"]));
        a.items.insert(6653, item(3000, &[], &["SpellDamage"]));
        a.items
            .insert(3153, item(3200, &[], &["Damage", "AttackSpeed"]));
        let st = OverlayState::default();
        st.set_champion(Some("KogMaw".into()));
        st.set_path(Some("KogMaw".into()), vec![3153], Vec::new());
        let game = |items: &[i64]| {
            game(
                vec![player("KogMaw", Team::Order, "NONE", items, 0)],
                vec![],
                600.0,
            )
        };
        let wanted = |items: &[i64]| cards_wanted(&lock(&st.me), &game(items), &a);
        let cards = || Arc::new(crate::mayhem::tests::rank(8));
        let take = |items: &[i64]| {
            let (alias, build) = wanted(items).unwrap();
            let style = build.as_ref().and_then(Profile::style);
            st.set_game_cards(&alias, cards(), build.as_ref().map(Profile::rounded));
            style
        };
        // sem itens: a build importada
        assert_eq!(take(&[]), Some(Style::Attack));
        assert!(wanted(&[]).is_none(), "nada mudou");
        assert!(wanted(&[2003]).is_none(), "poção não muda a build");
        // comprou AP: a ordem muda
        assert_eq!(take(&[3089, 6653]), Some(Style::Ap));
        assert!(wanted(&[3089, 6653]).is_none());
        // estilo escolhido na janela vale no lugar da importada, até você comprar
        st.set_style("KogMaw", Some(Style::Tank));
        assert_eq!(take(&[]), Some(Style::Tank));
        // olhar outro campeão na janela não mexe no seu
        st.set_style("Lux", Some(Style::Ap));
        assert!(wanted(&[]).is_none());
        // a janela refez a ordem: na partida ela é refeita com a mochila
        st.set_cards("KogMaw", cards());
        assert!(wanted(&[]).is_some());
        // seleção nova: esquece o estilo e a build da anterior, até importar de novo
        st.new_selection();
        // (o campeão também sai na seleção nova: volta com a escolha dela)
        st.set_champion(Some("KogMaw".into()));
        assert_eq!(take(&[]), None);
        st.set_path(Some("KogMaw".into()), vec![3153], Vec::new());
        assert_eq!(take(&[]), Some(Style::Attack));
        // build não importado: vale o que a janela mostra (só para o seu campeão)
        st.set_champion(Some("Lux".into()));
        st.set_champion(Some("KogMaw".into()));
        st.set_shown_path("Lux", vec![3153]);
        assert!(wanted(&[]).unwrap().1.is_none());
        st.set_shown_path("KogMaw", vec![3089]);
        assert_eq!(take(&[]), Some(Style::Ap));
    }

    #[test]
    fn frame_uses_my_champion_and_the_settings() {
        let a = assets();
        let g = game(
            vec![
                player("Chogath", Team::Chaos, "JUNGLE", &[1001], 90),
                player("Viego", Team::Order, "JUNGLE", &[3071], 100),
            ],
            vec![],
            600.0,
        );
        let me = Me {
            alias: Some("chogath".into()),
            path: vec![1001, 1037],
            ..Default::default()
        };
        let settings = OverlaySettings::default();
        let mut h = GoldHistory::default();
        let inputs = Inputs {
            game: &g,
            me: &me,
            assets: Some(&a),
            hud: HudConfig::default(),
            settings: &settings,
            w: 1920.0,
            h: 1080.0,
        };
        let f = build_frame(&inputs, &mut h);
        assert_eq!(
            f.cs,
            Some(Cs {
                total: 90,
                per_min: 9.0
            })
        );
        assert_eq!(
            f.next_item,
            Some(NextItem {
                id: 1037,
                cost: 875,
                part: None,
            })
        );
        assert_eq!(f.lanes.len(), 1);
        assert!(!f.lanes[0].ally_ahead);
        let graph = f.graph.unwrap();
        assert_eq!(graph.points, vec![(600.0, 300.0 - 3000.0)]);
        let fewer = OverlaySettings {
            gold_graph: false,
            cs_per_min: false,
            ..OverlaySettings::default()
        };
        let f = build_frame(
            &Inputs {
                settings: &fewer,
                ..inputs
            },
            &mut h,
        );
        assert!(f.graph.is_none() && f.cs.is_none());
        // Sem saber quem é você: nada que dependa disso.
        let nobody = Me::default();
        let f = build_frame(
            &Inputs {
                me: &nobody,
                settings: &OverlaySettings::default(),
                ..inputs
            },
            &mut h,
        );
        assert!(f.cs.is_none() && f.next_item.is_none() && f.lanes.is_empty());
    }

    #[test]
    fn alt_click_marks_only_when_the_board_is_on() {
        let assets = enemy_spells::tests::assets();
        let flash = "GeneratedTip_SummonerSpell_SummonerFlash_DisplayName";
        let mut enemy = player("Ahri", Team::Order, "MIDDLE", &[], 0);
        enemy.spells = [flash.into(), String::new()];
        let mut me = player("Chogath", Team::Chaos, "JUNGLE", &[], 0);
        me.spells = [flash.into(), String::new()];
        let mut g = game(vec![me, enemy], vec![], 572.0);
        let st = OverlayState::default();
        st.set_champion(Some("Chogath".into()));
        // Jogo no segundo monitor: o clique vem em coordenadas da tela.
        let rect = GameRect {
            x: 2560,
            y: 100,
            w: 1920,
            h: 1080,
            foreground: true,
        };
        let on = OverlaySettings {
            spells: true,
            ..Default::default()
        };
        let make = |g: &Game, s: &OverlaySettings, edit: bool| {
            board(g, &lock(&st.me), Some(&assets), s, rect, edit)
        };
        // desligado por padrão, com o overlay desligado, no modo de ajuste ou fora do Rift
        assert!(make(&g, &OverlaySettings::default(), false).is_none());
        let no_overlay = OverlaySettings {
            enabled: false,
            ..on.clone()
        };
        assert!(make(&g, &no_overlay, false).is_none());
        assert!(make(&g, &on, true).is_none());
        g.map = 12;
        assert!(make(&g, &on, false).is_none());
        g.map = 11;
        let b = make(&g, &on, false).unwrap();
        // só o inimigo, mesmo com você do lado vermelho
        assert_eq!(b.slots.len(), 1);
        assert_eq!(b.slots[0].champion, "Ahri");
        let icon = b.slots[0].icon;
        let (x, y) = (2560 + icon.x as i32 + 10, 100 + icon.y as i32 + 10);
        assert!(st.mark_spell(x, y).is_none(), "sem placar, nada");
        assert!(st.set_board(b).is_empty());
        assert!(st.mark_spell(x - 2560, y).is_none(), "outro monitor");
        let (views, text) = st.mark_spell(x, y).unwrap();
        assert_eq!((views[0].champion_id, views[0].spell), (103, 4));
        assert_eq!(text.as_deref(), Some("Ahri Flash ~14:33"));
        // cancelar não copia nada
        let (views, text) = st.mark_spell(x, y).unwrap();
        assert!(views.is_empty() && text.is_none());
        // sem a cópia, marca igual
        let quiet = OverlaySettings {
            spells_copy: false,
            ..on.clone()
        };
        st.set_board(make(&g, &quiet, false).unwrap());
        let (views, text) = st.mark_spell(x, y).unwrap();
        assert!(views.len() == 1 && text.is_none());
        // a contagem segue nos quadros até o feitiço voltar
        g.time = 700.0;
        assert_eq!(st.set_board(make(&g, &on, false).unwrap()).len(), 1);
        g.time = 873.5;
        assert!(st.set_board(make(&g, &on, false).unwrap()).is_empty());
        assert!(lock(&st.spells).is_empty());
    }

    /// Troca o que está na área de transferência do PC: só à mão (`--ignored`).
    #[test]
    #[ignore = "escreve na área de transferência"]
    fn copies_to_the_clipboard() {
        assert!(win::copy("Cho'Gath Exaustão ~14:32"));
    }

    #[test]
    fn preview_fits_the_screen() {
        let f = preview_frame(
            &OverlaySettings::default(),
            &HudConfig::default(),
            2560.0,
            1080.0,
        );
        let g = f.graph.unwrap();
        assert!(g.rect.x > 0.0 && g.rect.x + g.rect.w < 2560.0);
        assert!(g.rect.y + g.rect.h < 1080.0);
        assert_eq!(f.lanes.len(), 5);
        assert!(f.next_skill.is_some() && f.opponent.is_some() && f.stats.is_some());
        let kinds: Vec<&str> = f.objectives.iter().map(|o| o.kind.as_str()).collect();
        assert_eq!(kinds, ["dragon", "baron", "herald", "cannon"]);
        assert_eq!(f.counters.len(), 1);
    }

    #[test]
    fn next_skill_follows_the_build_and_the_rules() {
        let order = "QWEQQRQEQEREEWW";
        assert_eq!(max_order(order), vec!['Q', 'E', 'W']);
        let key = |ranks, level| next_skill(order, ranks, level).map(|s| s.key);
        // Nível 1 sem ponto gasto: Q.
        assert_eq!(key([0, 0, 0, 0], 1).as_deref(), Some("Q"));
        // Sem ponto para gastar: nada.
        assert_eq!(key([1, 0, 0, 0], 1), None);
        // Nível 6 com Q3 W1 E1: R.
        assert_eq!(key([3, 1, 1, 0], 6).as_deref(), Some("R"));
        // Você subiu W no lugar de Q no 4: no 5, segue a ordem (o Q que falta).
        assert_eq!(key([1, 2, 1, 0], 5).as_deref(), Some("Q"));
        // Q no nível 2 não pode (rank 2 só no 3): o próximo da ordem que cabe.
        assert_eq!(key([1, 0, 0, 0], 2).as_deref(), Some("W"));
        // Depois do fim da ordem (17+, um ponto sobrando): ultimate, depois a prioridade.
        assert_eq!(key([5, 4, 5, 2], 17).as_deref(), Some("R"));
        assert_eq!(key([5, 4, 5, 3], 18).as_deref(), Some("W"));
        // Sem ordem do build: nada.
        assert_eq!(next_skill("", [0, 0, 0, 0], 1), None);
        // Ultimate desde o nível 1 (gasta mais que o nível): nada.
        assert_eq!(key([0, 0, 0, 1], 1), None);
        assert!(can_level(0, 2, 5) && !can_level(0, 2, 4) && !can_level(3, 1, 10));
    }

    #[test]
    fn skills_come_from_the_import_and_reset_with_the_champion() {
        let st = OverlayState::default();
        st.set_skills(Some("Chogath".into()), "QWE".into());
        st.set_path(Some("Chogath".into()), vec![1001], Vec::new());
        assert_eq!(lock(&st.me).skills, "QWE");
        st.set_champion(Some("Viego".into()));
        assert!(lock(&st.me).skills.is_empty());
        st.set_skills(None, "EQW".into());
        st.new_selection();
        assert!(lock(&st.me).skills.is_empty());
    }

    #[test]
    fn objective_timers_after_kills() {
        let dragon = |t: f64, kind: &str| Event {
            name: "DragonKill".into(),
            time: t,
            target: None,
            dragon: Some(kind.into()),
        };
        let baron = |t: f64| Event {
            name: "BaronKill".into(),
            time: t,
            target: None,
            dragon: None,
        };
        let at = |events: Vec<Event>, time: f64| objective_timers(&game(vec![], events, time));
        assert!(at(vec![], 600.0).is_empty());
        // Dragão abatido aos 10:00 já voltou aos 15:00; Barão aos 21:40 volta aos 27:40.
        let t = at(vec![dragon(600.0, "Fire"), baron(1300.0)], 1400.0);
        assert_eq!(t.len(), 1);
        assert_eq!(
            (t[0].kind.as_str(), t[0].seconds, t[0].soon),
            ("baron", 260.0, false)
        );
        let t = at(vec![dragon(600.0, "Fire")], 850.0);
        assert_eq!(
            (t[0].kind.as_str(), t[0].seconds, t[0].soon),
            ("dragon", 50.0, true)
        );
        // Quatro dragões: pode ser a alma (não sabemos de quem foram).
        let four = || (0..4).map(|i| dragon(600.0 + 400.0 * f64::from(i), "Water"));
        assert_eq!(at(four().collect(), 1900.0)[0].kind, "dragonOrElder");
        // Sete: alguém tem a alma; o próximo é o Ancião (6 min).
        let seven = (0..7).map(|i| dragon(600.0 + 400.0 * f64::from(i), "Air"));
        let t = at(seven.collect(), 3100.0);
        assert_eq!(
            (t[0].kind.as_str(), t[0].seconds),
            ("elder", 3000.0 + 360.0 - 3100.0)
        );
        let elder: Vec<Event> = four().chain([dragon(2500.0, "Elder")]).collect();
        assert_eq!(at(elder, 2600.0)[0].kind, "elder");
    }

    #[test]
    fn opponent_stats_and_trinket() {
        let a = assets();
        let mut me = player("Chogath", Team::Order, "JUNGLE", &[3133], 90);
        me.kills = 3;
        me.assists = 5;
        me.deaths = 2;
        me.ward_score = 12.0;
        me.level = 10;
        let mut ally = player("Lux", Team::Order, "MIDDLE", &[], 100);
        ally.kills = 7;
        let mut enemy = player("Viego", Team::Chaos, "JUNGLE", &[3071], 70);
        enemy.level = 11;
        enemy.kills = 9;
        let g = game(vec![me, ally, enemy], vec![], 600.0);
        let me = &g.players[0];
        assert_eq!(
            opponent(&g, me, &a),
            Some(Opponent {
                alias: "Viego".into(),
                cs: 20,
                level: -1,
                gold: 1100 - 3000,
            })
        );
        // Sem posição (fora da ranqueada): nada.
        let nopos = player("Chogath", Team::Order, "", &[3133], 90);
        assert_eq!(opponent(&g, &nopos, &a), None);
        let st = stats(&g, me);
        assert_eq!(st.kda, 4.0);
        assert_eq!(st.kill_share, Some(0.8));
        assert!((st.vision_per_min - 1.2).abs() < 1e-9);
        // Sem abates do time: sem participação.
        let quiet = game(
            vec![player("Chogath", Team::Order, "JUNGLE", &[], 0)],
            vec![],
            30.0,
        );
        let st = stats(&quiet, &quiet.players[0]);
        assert_eq!((st.kill_share, st.vision_per_min, st.kda), (None, 0.0, 0.0));
        // Berloque: só depois de 1:30, e some quando você tem um.
        assert!(missing_trinket(&g, me, &a));
        assert!(!missing_trinket(&quiet, &quiet.players[0], &a));
        let with = player("Chogath", Team::Order, "JUNGLE", &[3340], 0);
        assert!(!missing_trinket(&g, &with, &a));
    }

    #[test]
    fn frame_has_the_new_widgets_only_when_on() {
        let a = assets();
        let mut g = game(
            vec![
                player("Chogath", Team::Order, "JUNGLE", &[1001], 90),
                player("Viego", Team::Chaos, "JUNGLE", &[3071], 100),
            ],
            vec![Event {
                name: "BaronKill".into(),
                time: 1500.0,
                target: None,
                dragon: None,
            }],
            1600.0,
        );
        g.abilities = Some([0, 0, 0, 0]);
        g.level = Some(1);
        let me = Me {
            alias: Some("Chogath".into()),
            skills: "QWE".into(),
            ..Default::default()
        };
        let on = OverlaySettings::default();
        let inputs = Inputs {
            game: &g,
            me: &me,
            assets: Some(&a),
            hud: HudConfig::default(),
            settings: &on,
            w: 1920.0,
            h: 1080.0,
        };
        let f = build_frame(&inputs, &mut GoldHistory::default());
        assert_eq!(f.next_skill.map(|n| n.key).as_deref(), Some("Q"));
        // A volta do Barão e a próxima onda com canhão (aos 26:40 não há nascimento por vir).
        let kinds: Vec<&str> = f.objectives.iter().map(|o| o.kind.as_str()).collect();
        assert_eq!(kinds, ["baron", "cannon"]);
        assert_eq!(f.opponent.map(|o| o.alias).as_deref(), Some("Viego"));
        assert!(f.stats.is_some() && f.no_trinket);
        let off = OverlaySettings {
            skill_order: false,
            objectives: false,
            opponent: false,
            stats: false,
            trinket: false,
            waves: false,
            spawns: false,
            counter_items: false,
            ..OverlaySettings::default()
        };
        let f = build_frame(
            &Inputs {
                settings: &off,
                ..inputs
            },
            &mut GoldHistory::default(),
        );
        assert!(f.next_skill.is_none() && f.objectives.is_empty() && f.opponent.is_none());
        assert!(f.stats.is_none() && !f.no_trinket && f.counters.is_empty());
    }

    #[test]
    fn spawns_and_cannon_waves_only_on_the_rift() {
        let a = assets();
        let me = Me {
            alias: Some("Chogath".into()),
            ..Default::default()
        };
        let frame = |g: &Game| {
            let s = OverlaySettings::default();
            build_frame(
                &Inputs {
                    game: g,
                    me: &me,
                    assets: Some(&a),
                    hud: HudConfig::default(),
                    settings: &s,
                    w: 1920.0,
                    h: 1080.0,
                },
                &mut GoldHistory::default(),
            )
        };
        // 7:00: as Vastilarvas nascem em 1 min (destaque) e o canhão vem com a primeira onda que
        // tiver; o `MinionsSpawning` aos 0:30 é o começo da conta.
        let spawn = Event {
            name: "MinionsSpawning".into(),
            time: 30.0,
            target: None,
            dragon: None,
        };
        let players = || vec![player("Chogath", Team::Order, "JUNGLE", &[], 0)];
        let g = game(players(), vec![spawn], 420.0);
        let f = frame(&g);
        let grubs = f.objectives.iter().find(|o| o.kind == "grubs").unwrap();
        assert!(grubs.soon && grubs.seconds == 60.0);
        let cannon = f.objectives.iter().find(|o| o.kind == "cannon").unwrap();
        // Ondas aos 7:00 (14ª) e 7:30 (15ª, com canhão).
        assert_eq!(cannon.seconds, 30.0);
        // No ARAM e em outro modo no mesmo mapa: nada disso.
        let mut aram = game(players(), Vec::new(), 420.0);
        aram.map = ARAM_MAP;
        aram.mode = "ARAM".into();
        assert!(frame(&aram).objectives.is_empty());
        let mut other = game(players(), Vec::new(), 420.0);
        other.mode = "URF".into();
        assert!(frame(&other).objectives.is_empty());
    }
}
