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
//! As contas ficam nos módulos de `overlay/` e no `shop.rs` (testáveis); a janela
//! (`src/lib/overlay/`) só desenha o `Frame`. Aqui: o estado entre as voltas, a janela, o `game.cfg`
//! e o começo e o fim do laço da partida (`overlay/game_loop.rs`).

mod frame;
mod game_loop;
mod input;
mod map;
mod me;
mod offers;
mod preview;
mod skills;

pub use frame::{Frame, GoldHistory, InhibTimer, Inputs, ObjectiveTimer, build_frame};
pub(crate) use map::parse_barracks;
pub use map::{BARON_RESPAWN, DRAGON_RESPAWN, ELDER_RESPAWN, inhib_timers};
pub use me::Me;
pub(crate) use me::find_me;
#[cfg(windows)]
pub use offers::read_game_band;

use game_loop::follow_game;
use preview::preview_frame;

use crate::app::Shared;
use crate::enemy_spells::{self, Slot, Timer};
use crate::fit::Style;
use crate::hud;
use crate::live::{self, Team};
use crate::lola::averages::Reference;
use crate::mayhem::Cards;
use crate::scout::Scouting;
use crate::sync_util::lock;
use crate::win32::{self as win, GameRect};
use serde::Deserialize;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder};

pub const LABEL: &str = "overlay";
/// Voltas do laço (≈ segundos) até pedir de novo as cartas ou as médias que não vieram.
const RETRY: u32 = 60;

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

fn is_overlay(hwnd: isize) -> bool {
    hwnd != 0 && OVERLAY_HWND.load(Ordering::Relaxed) == hwnd
}

/// Área do jogo agora. Contam como o jogo em primeiro plano o próprio jogo, um widget de navegador
/// com o foco (`web.rs`: ele fica por cima) e o overlay (se um clique o ativou).
fn game_area() -> Option<GameRect> {
    let (rect, front) = win::game_rect()?;
    Some(GameRect {
        foreground: rect.foreground || crate::web::is_ours(front) || is_overlay(front),
        ..rect
    })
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

impl OverlayState {
    /// Campeão travado na seleção (chamado pelo `app.rs`). Outro campeão: a ordem de compra
    /// guardada era do anterior (de outra partida ou de uma troca) e deixa de valer.
    pub fn set_champion(&self, alias: Option<String>) {
        if let Some(alias) = alias {
            lock(&self.me).switch_to(alias);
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
        if let Some(alias) = alias {
            me.switch_to(alias);
        }
        me.skills = skills;
    }
    /// Ordens de compra das duas builds do conjunto importado (chamado na importação dos itens).
    pub fn set_path(&self, alias: Option<String>, path: Vec<i64>, alt: Vec<i64>) {
        let mut me = lock(&self.me);
        if let Some(alias) = alias {
            me.switch_to(alias);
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
    /// Nada para ler na tela nem placar para clicar (overlay desligado, sem a partida ou sem a
    /// janela do jogo).
    fn pause_inputs(&self) {
        *lock(&self.scan) = None;
        self.clear_board();
    }
    /// Partida nova: nada da anterior (gráfico, tecla segurada, primeiro plano, placar, feitiços,
    /// comparação, scout). O modo de ajuste aberto antes da partida também sai: com ele a janela
    /// pega o mouse na tela toda e o clique não chega ao jogo (na partida, ele só liga pela bandeja
    /// ou pelas configurações). Devolve o número da sessão das threads desta partida.
    fn begin_session(&self) -> u32 {
        self.edit.store(false, Ordering::Relaxed);
        lock(&self.history).clear();
        self.tab.store(false, Ordering::Relaxed);
        self.foreground.store(false, Ordering::Relaxed);
        self.pause_inputs();
        lock(&self.spells).clear();
        *lock(&self.versus) = None;
        *lock(&self.grab) = Grab::default();
        let mut scout = lock(&self.scout);
        *scout = Scouting::default();
        self.session.fetch_add(1, Ordering::SeqCst).wrapping_add(1)
    }
    /// Fim da partida: as threads da tecla do placar e da leitura das cartas saem, o modo de ajuste
    /// desliga e a janela e os widgets de navegador fecham.
    fn end_session(&self, app: &AppHandle) {
        self.session.fetch_add(1, Ordering::SeqCst);
        self.edit.store(false, Ordering::Relaxed);
        *lock(&LAST) = None;
        close_window(app);
        crate::web::stop(app);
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

// ---------------------------------------------------------------- janela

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
                    publish(&handle, frame);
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

/// Manda o quadro para a janela e guarda como o último.
fn publish(app: &AppHandle, frame: Frame) {
    let _ = app.emit_to(LABEL, "overlay", &frame);
    *lock(&LAST) = Some(frame);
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
        st.end_session(&app);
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

/// Só nos testes de fora do módulo: o campeão e a ordem de compra guardados pela importação.
#[cfg(test)]
impl OverlayState {
    pub(crate) fn path_of(&self) -> (Option<String>, Vec<i64>) {
        let me = lock(&self.me);
        (me.alias.clone(), me.path.clone())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::frame::*;
    use super::game_loop::{board, cards_wanted, versus_wanted};
    use super::map::*;
    use super::preview::preview_frame;
    use super::*;
    use crate::assets::Assets;
    use crate::assets::Named;
    use crate::fit::{Profile, Style};
    use crate::hud::HudConfig;
    use crate::live::Event;
    use crate::live::{ARAM_MAP, Game, Player, RIFT_GAME_MODE};
    use crate::settings::OverlaySettings;
    use crate::shop::NextItem;
    use std::collections::HashMap;

    pub(crate) fn item(price: u32, from: &[i64], cats: &[&str]) -> Named {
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
    pub(crate) fn assets() -> Assets {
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

    pub(crate) fn player(alias: &str, team: Team, pos: &str, items: &[i64], cs: u32) -> Player {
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
