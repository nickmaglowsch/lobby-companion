//! Widgets de navegador no overlay (pedido do usuário em 2026-12-05): cada um é uma página fixa
//! (Spotify, YouTube, um stream…) numa janela própria por cima do jogo, quantos o jogador quiser
//! (`Settings.overlay.webs`, até `WEB_LIMIT`).
//!
//! - Janela `web-<id>` com duas webviews: a barra nossa (`webbar-<id>`, a página do app em
//!   `#web=<id>`, `src/lib/overlay/WebBar.svelte`) em cima e a página externa (`webpage-<id>`) embaixo.
//!   A página externa não está em capacidade nenhuma e é de outra origem: o Tauri não deixa ela chamar
//!   comando nenhum. Ela não navega para fora de `http`/`https` nem para `*.localhost` (o endereço do
//!   próprio app, que tem os comandos), não abre janela nova (o link abre no próprio widget) e não baixa
//!   arquivo.
//! - **Só aceita o mouse com ele em cima**: a janela deixa o clique passar (vai para o jogo) até o
//!   cursor entrar nela (`GetCursorPos`, a cada 30 ms, só leitura). Aí ela aceita o mouse e o foco,
//!   a barra aparece (arrastar, fixar/só no placar, volume, voltar, início, recarregar, esconder e a
//!   alça do tamanho; as bordas também mudam o tamanho) e, quando o cursor sai, o primeiro plano volta
//!   para o jogo (só troca a janela ativa: nada de tecla ou clique).
//! - Aparece com o jogo (ou um widget) em primeiro plano: fixado, sempre; senão só com a tecla do
//!   placar segurada. A tecla própria do widget (com Ctrl/Shift/Alt) abre e fecha na partida.
//! - Volume: o WebView2 não tem volume por página. Um script em todos os quadros da página multiplica
//!   o volume de cada `<audio>`/`<video>` e do Web Audio pelo do widget; com 0, o WebView2 também fica
//!   mudo (`IsMuted`).
//! - Posição e tamanho arrastados viram configuração (fração da tela do jogo e pixels da página). As
//!   janelas existem na partida e no modo de ajuste; fechar a partida fecha todas (a música para).

use crate::app::Shared;
use crate::settings::{OverlaySettings, WEB_MAX, WEB_MIN, WebWidget};
use crate::win32::{self as win, GameRect};
use serde::Serialize;
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tauri::webview::{NewWindowResponse, PageLoadEvent, WebviewBuilder};
use tauri::window::WindowBuilder;
use tauri::{
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, PhysicalPosition, PhysicalSize, Url,
    WebviewUrl, WindowEvent,
};

/// Altura da barra em pixels CSS.
pub const BAR: f64 = 28.0;
/// Depois de arrastar, quanto esperar sem mexer para gravar.
const SAVE_AFTER: Duration = Duration::from_millis(500);

fn window_label(id: u32) -> String {
    format!("web-{id}")
}
fn bar_label(id: u32) -> String {
    format!("webbar-{id}")
}
fn page_label(id: u32) -> String {
    format!("webpage-{id}")
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Endereço que o widget pode abrir: `http`/`https`, sem usuário e senha, nunca `localhost` ou
/// `*.localhost` (no Windows o app e os protocolos dele são `http://<nome>.localhost`: lá a página
/// ganharia os comandos do app).
pub fn allowed(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
        && url.username().is_empty()
        && url.password().is_none()
        && url.host_str().is_some_and(|h| {
            let h = h.trim_end_matches('.').to_ascii_lowercase();
            !h.is_empty() && h != "localhost" && !h.ends_with(".localhost")
        })
}

/// O endereço digitado (sem esquema vira `https://`), se puder ser aberto.
pub fn parse_url(s: &str) -> Option<Url> {
    let s = s.trim();
    if s.is_empty() || s.chars().any(char::is_whitespace) {
        return None;
    }
    let full = if s.contains("://") {
        s.to_string()
    } else {
        format!("https://{s}")
    };
    Url::parse(&full).ok().filter(allowed)
}

/// Canto de um widget sem posição salva: um ao lado do outro, a partir do meio-alto da tela.
fn default_pos(index: usize) -> (f64, f64) {
    let i = index as f64;
    (0.30 + 0.03 * i, 0.12 + 0.04 * i)
}

/// Lugar da janela (pixels físicos: x, y, largura, altura) dentro da área do jogo.
fn place(area: GameRect, w: &WebWidget, index: usize, scale: f64) -> (i32, i32, u32, u32) {
    let pw = (f64::from(w.width) * scale).round().max(1.0);
    let ph = ((f64::from(w.height) + BAR) * scale).round().max(1.0);
    let (fx, fy) = w.pos.unwrap_or_else(|| default_pos(index));
    let (aw, ah) = (f64::from(area.w), f64::from(area.h));
    let x = (fx * aw).round().min(aw - pw).max(0.0);
    let y = (fy * ah).round().min(ah - ph).max(0.0);
    (area.x + x as i32, area.y + y as i32, pw as u32, ph as u32)
}

/// Posição (fração) e tamanho (pixels CSS da página) de um lugar na tela.
fn geometry(area: GameRect, rect: (i32, i32, u32, u32), scale: f64) -> ((f64, f64), u32, u32) {
    let fx = f64::from(rect.0 - area.x) / f64::from(area.w.max(1));
    let fy = f64::from(rect.1 - area.y) / f64::from(area.h.max(1));
    let r = |v: f64| (v * 10_000.0).round() / 10_000.0;
    let scale = if scale > 0.0 { scale } else { 1.0 };
    let w = (f64::from(rect.2) / scale).round() as u32;
    let h = (f64::from(rect.3) / scale - BAR).round().max(0.0) as u32;
    (
        (r(fx.clamp(0.0, 1.0)), r(fy.clamp(0.0, 1.0))),
        w.clamp(WEB_MIN.0, WEB_MAX.0),
        h.clamp(WEB_MIN.1, WEB_MAX.1),
    )
}

/// Tecla do widget segurada agora: a tecla e exatamente os modificadores pedidos.
fn hotkey_down(vk: u32, mods: u8) -> bool {
    const CTRL: u32 = 0x11;
    const SHIFT: u32 = 0x10;
    const ALT: u32 = 0x12;
    vk != 0
        && win::key_down(vk)
        && win::key_down(CTRL) == (mods & 1 != 0)
        && win::key_down(SHIFT) == (mods & 2 != 0)
        && win::key_down(ALT) == (mods & 4 != 0)
}

/// O que a barra mostra (`web-state`).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BarState {
    pub id: u32,
    pub name: String,
    /// Endereço fixo do widget (o botão de início volta para ele).
    pub url: String,
    /// Título da página aberta agora.
    pub title: String,
    pub pinned: bool,
    pub volume: u8,
    /// Mouse em cima: a barra aparece.
    pub hover: bool,
    /// Modo de ajuste: a barra fica sempre à vista.
    pub edit: bool,
}

/// Um widget com janela.
struct Live {
    id: u32,
    /// Endereço fixo em uso (muda quando a configuração muda).
    url: String,
    volume: u8,
    /// Posição e tamanho da configuração da última vez que a janela foi posta no lugar.
    pos: Option<(f64, f64)>,
    size: (u32, u32),
    /// Aberto pela tecla dele (começa como "fixado").
    open: bool,
    key_was: bool,
    shown: bool,
    hover: bool,
    /// Lugar na tela (pixels físicos), dos eventos da janela.
    rect: (i32, i32, u32, u32),
    scale: f64,
    hwnd: isize,
    title: String,
    /// O jogador arrastou ou mudou o tamanho: grava quando ele parar.
    dirty: Option<Instant>,
}

#[derive(Default)]
struct Inner {
    config: Vec<WebWidget>,
    live: Vec<Live>,
    area: Option<GameRect>,
    edit: bool,
    /// Tecla do placar e se ela está segurada.
    key: u32,
    tab: bool,
    /// Jogo ou widget em primeiro plano.
    fg: bool,
}

impl Inner {
    fn find(&mut self, id: u32) -> Option<&mut Live> {
        self.live.iter_mut().find(|l| l.id == id)
    }

    fn bar_state(&self, id: u32) -> Option<BarState> {
        let w = self.config.iter().find(|w| w.id == id)?;
        let l = self.live.iter().find(|l| l.id == id)?;
        Some(BarState {
            id,
            name: w.name.clone(),
            url: l.url.clone(),
            title: l.title.clone(),
            pinned: w.pinned,
            volume: w.volume,
            hover: l.hover,
            edit: self.edit,
        })
    }
}

/// Janelas dos widgets de navegador (estado do app).
#[derive(Default)]
pub struct Webs {
    inner: Mutex<Inner>,
    /// Serializa quem mexe nas janelas (o laço da partida, a thread do mouse e os comandos). Nunca
    /// pego na thread principal: criar a janela espera por ela.
    run: Mutex<()>,
    /// Geração da thread do mouse e das teclas (muda quando os widgets fecham).
    thread: AtomicU64,
    /// Janela em primeiro plano na última volta da thread.
    front: AtomicI64,
}

/// Janelas dos widgets, para `is_ours` (lido pelo overlay sem passar pelo estado do app).
static OURS: Mutex<Vec<isize>> = Mutex::new(Vec::new());

/// Todos os widgets no topo das janelas sempre por cima (acima do overlay).
pub fn raise_all() {
    for h in lock(&OURS).iter() {
        win::raise(*h);
    }
}

/// A janela é de um widget de navegador.
pub fn is_ours(hwnd: isize) -> bool {
    hwnd != 0 && lock(&OURS).contains(&hwnd)
}

fn state(app: &AppHandle) -> Option<Arc<Webs>> {
    app.try_state::<Arc<Webs>>().map(|s| s.inner().clone())
}

/// Script em todos os quadros da página: volume de mídia e Web Audio vezes o do widget.
fn volume_script(volume: u8) -> String {
    const SCRIPT: &str = r#"(() => {
  if (window.__lcVol) return;
  let k = __K__;
  const clamp = (v) => Math.min(1, Math.max(0, v));
  const P = HTMLMediaElement.prototype;
  const d = Object.getOwnPropertyDescriptor(P, "volume");
  const want = new WeakMap();
  const seen = new Set();
  const put = (m) => {
    try {
      if (!want.has(m)) { want.set(m, d.get.call(m)); seen.add(new WeakRef(m)); }
      d.set.call(m, clamp(want.get(m) * k));
    } catch (e) {}
  };
  Object.defineProperty(P, "volume", {
    configurable: true, enumerable: true,
    get() { return want.has(this) ? want.get(this) : d.get.call(this); },
    set(v) {
      if (typeof v !== "number" || !(v >= 0 && v <= 1)) return d.set.call(this, v);
      if (!want.has(this)) seen.add(new WeakRef(this));
      want.set(this, v);
      d.set.call(this, clamp(v * k));
    },
  });
  const play = P.play;
  P.play = function () { put(this); return play.apply(this, arguments); };
  document.addEventListener("play", (e) => { if (e.target instanceof HTMLMediaElement) put(e.target); }, true);
  const gains = new Set();
  const B = window.BaseAudioContext && BaseAudioContext.prototype;
  const dd = B && Object.getOwnPropertyDescriptor(B, "destination");
  if (dd && dd.get) {
    const own = new WeakMap();
    Object.defineProperty(B, "destination", {
      configurable: true, enumerable: true,
      get() {
        const real = dd.get.call(this);
        if (window.OfflineAudioContext && this instanceof OfflineAudioContext) return real;
        let g = own.get(this);
        if (!g) {
          try {
            g = this.createGain();
            g.gain.value = k;
            g.connect(real);
            Object.defineProperty(g, "maxChannelCount", { get: () => real.maxChannelCount });
            own.set(this, g);
            gains.add(new WeakRef(g));
          } catch (e) { return real; }
        }
        return g;
      },
    });
  }
  const tell = (w) => { try { w.postMessage({ __lcVolume: k }, "*"); } catch (e) {} };
  const set = (v) => {
    if (typeof v !== "number" || !(v >= 0 && v <= 1)) return;
    k = v;
    document.querySelectorAll("video, audio").forEach(put);
    for (const r of seen) { const m = r.deref(); if (m) put(m); else seen.delete(r); }
    for (const r of gains) { const g = r.deref(); if (g) g.gain.value = k; else gains.delete(r); }
    for (let i = 0; i < window.frames.length; i++) tell(window.frames[i]);
  };
  window.addEventListener("message", (e) => {
    const m = e.data;
    if (!m || typeof m !== "object") return;
    if ("__lcVolume" in m && e.source === window.parent && window.parent !== window) set(+m.__lcVolume);
    if (m.__lcAsk === 1 && e.source) tell(e.source);
  });
  if (window.parent !== window) { try { window.parent.postMessage({ __lcAsk: 1 }, "*"); } catch (e) {} }
  Object.defineProperty(window, "__lcVol", { value: set });
})();"#;
    SCRIPT.replace(
        "__K__",
        &format!("{:.2}", f64::from(volume.min(100)) / 100.0),
    )
}

/// Volume da página: o script e, com 0, o WebView2 mudo.
fn apply_volume(app: &AppHandle, id: u32, volume: u8) {
    let Some(page) = app.get_webview(&page_label(id)) else {
        return;
    };
    let v = f64::from(volume.min(100)) / 100.0;
    let _ = page.eval(format!("window.__lcVol && window.__lcVol({v:.2})"));
    #[cfg(windows)]
    {
        use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2_8;
        use windows::core::Interface;
        let _ = page.with_webview(move |wv| {
            // SAFETY: chamadas COM no WebView2 da página, na thread dele (`with_webview`); um runtime
            // antigo sem a interface 8 só não fica mudo (o script continua valendo).
            unsafe {
                if let Ok(core) = wv.controller().CoreWebView2()
                    && let Ok(core) = core.cast::<ICoreWebView2_8>()
                {
                    let _ = core.SetIsMuted(volume == 0);
                }
            }
        });
    }
}

/// Manda o estado para a barra do widget.
fn emit_bar(app: &AppHandle, webs: &Webs, id: u32) {
    let state = lock(&webs.inner).bar_state(id);
    if let Some(state) = state {
        let _ = app.emit_to(bar_label(id), "web-state", state);
    }
}

/// Bordas das duas webviews dentro da janela (pixels físicos).
fn layout(app: &AppHandle, id: u32, size: PhysicalSize<u32>, scale: f64) {
    let bar = (BAR * scale).round() as u32;
    if let Some(b) = app.get_webview(&bar_label(id)) {
        let _ = b.set_position(PhysicalPosition::new(0, 0));
        let _ = b.set_size(PhysicalSize::new(size.width, bar.min(size.height)));
    }
    if let Some(p) = app.get_webview(&page_label(id)) {
        let _ = p.set_position(PhysicalPosition::new(0, bar.min(size.height)));
        let _ = p.set_size(PhysicalSize::new(
            size.width,
            size.height.saturating_sub(bar).max(1),
        ));
    }
}

/// Cria a janela de um widget (escondida). Devolve a escala da tela e o identificador da janela.
fn create(
    app: &AppHandle,
    webs: &Arc<Webs>,
    w: &WebWidget,
    url: Url,
    rect: (i32, i32, u32, u32),
) -> Option<(f64, isize)> {
    let id = w.id;
    let built = WindowBuilder::new(app, window_label(id))
        .title(format!("Lobby Companion Widget {id}"))
        .transparent(true)
        .decorations(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .shadow(false)
        .resizable(false)
        .focused(false)
        .focusable(false)
        .visible(false)
        .inner_size(f64::from(w.width), f64::from(w.height) + BAR)
        .min_inner_size(f64::from(WEB_MIN.0), f64::from(WEB_MIN.1) + BAR)
        .build();
    let window = match built {
        Ok(win) => win,
        Err(e) => {
            eprintln!("[web] erro ao criar a janela do widget {id}: {e}");
            return None;
        }
    };
    let bar = WebviewBuilder::new(bar_label(id), WebviewUrl::App(format!("#web={id}").into()))
        .transparent(true)
        .focused(false);
    let page_id = page_label(id);
    let nav_app = app.clone();
    let load_webs = webs.clone();
    let title_webs = webs.clone();
    let title_app = app.clone();
    let page = WebviewBuilder::new(page_id.clone(), WebviewUrl::External(url))
        .focused(false)
        .initialization_script_for_all_frames(volume_script(w.volume))
        .on_navigation(allowed)
        .on_new_window(move |url, _| {
            // Link que abriria outra janela: abre no próprio widget.
            if allowed(&url) {
                let (app, label) = (nav_app.clone(), page_id.clone());
                tauri::async_runtime::spawn(async move {
                    if let Some(p) = app.get_webview(&label) {
                        let _ = p.navigate(url);
                    }
                });
            }
            NewWindowResponse::Deny
        })
        .on_download(|_, _| false)
        .on_page_load(move |page, payload| {
            if payload.event() == PageLoadEvent::Finished {
                let volume = lock(&load_webs.inner).find(id).map(|l| l.volume);
                if let Some(v) = volume {
                    apply_volume(page.app_handle(), id, v);
                }
            }
        })
        .on_document_title_changed(move |_, title| {
            if let Some(l) = lock(&title_webs.inner).find(id) {
                l.title = title.chars().take(120).collect();
            }
            emit_bar(&title_app, &title_webs, id);
        });
    let size = (f64::from(w.width), f64::from(w.height));
    let added = window
        .add_child(
            bar,
            LogicalPosition::new(0.0, 0.0),
            LogicalSize::new(size.0, BAR),
        )
        .and_then(|_| {
            window.add_child(
                page,
                LogicalPosition::new(0.0, BAR),
                LogicalSize::new(size.0, size.1),
            )
        });
    if let Err(e) = added {
        eprintln!("[web] erro ao abrir a página do widget {id}: {e}");
        let _ = window.destroy();
        return None;
    }
    let scale = window.scale_factor().unwrap_or(1.0);
    #[cfg(windows)]
    let hwnd = window.hwnd().map(|h| h.0 as isize).unwrap_or(0);
    #[cfg(not(windows))]
    let hwnd = 0;
    let (webs_ev, app_ev) = (webs.clone(), app.clone());
    window.on_window_event(move |e| match e {
        WindowEvent::Resized(size) => {
            let scale = {
                let mut g = lock(&webs_ev.inner);
                let Some(l) = g.find(id) else { return };
                if (l.rect.2, l.rect.3) != (size.width, size.height) {
                    l.rect.2 = size.width;
                    l.rect.3 = size.height;
                    if l.hover {
                        l.dirty = Some(Instant::now());
                    }
                }
                l.scale
            };
            layout(&app_ev, id, *size, scale);
        }
        WindowEvent::Moved(p) => {
            let mut g = lock(&webs_ev.inner);
            if let Some(l) = g.find(id)
                && (l.rect.0, l.rect.1) != (p.x, p.y)
            {
                l.rect.0 = p.x;
                l.rect.1 = p.y;
                if l.hover {
                    l.dirty = Some(Instant::now());
                }
            }
        }
        WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
            if let Some(l) = lock(&webs_ev.inner).find(id) {
                l.scale = *scale_factor;
            }
        }
        _ => {}
    });
    let _ = window.set_position(PhysicalPosition::new(rect.0, rect.1));
    let _ = window.set_size(PhysicalSize::new(rect.2, rect.3));
    // Com as webviews já lá: as bordas de mudar o tamanho (do Tauri, sem a moldura) ficam por cima.
    let _ = window.set_resizable(true);
    let _ = window.set_ignore_cursor_events(true);
    layout(app, id, PhysicalSize::new(rect.2, rect.3), scale);
    if hwnd != 0 {
        lock(&OURS).push(hwnd);
    }
    Some((scale, hwnd))
}

fn destroy(app: &AppHandle, id: u32, hwnd: isize) {
    lock(&OURS).retain(|h| *h != hwnd);
    if let Some(w) = app.get_window(&window_label(id)) {
        let _ = w.destroy();
    }
}

/// Põe as janelas de acordo com a configuração e a área do jogo. Chamado pelo laço da partida a cada
/// segundo, pelo modo de ajuste e depois de salvar as configurações. `area` = `None`: jogo
/// minimizado ou fora da tela (as janelas ficam, escondidas: a música continua).
pub fn sync(app: &AppHandle, s: &OverlaySettings, area: Option<GameRect>, edit: bool) {
    let Some(webs) = state(app) else { return };
    let _run = lock(&webs.run);
    let wanted: Vec<WebWidget> = if s.enabled || edit {
        s.webs
            .iter()
            .filter(|w| parse_url(&w.url).is_some())
            .cloned()
            .collect()
    } else {
        Vec::new()
    };
    let (gone, area_changed) = {
        let mut g = lock(&webs.inner);
        let area_changed =
            g.area.map(|a| (a.x, a.y, a.w, a.h)) != area.map(|a| (a.x, a.y, a.w, a.h));
        g.config.clone_from(&wanted);
        if area.is_some() {
            g.area = area;
        }
        g.edit = edit;
        g.key = s.scoreboard_key;
        let (keep, gone): (Vec<Live>, Vec<Live>) = std::mem::take(&mut g.live)
            .into_iter()
            .partition(|l| wanted.iter().any(|w| w.id == l.id));
        g.live = keep;
        (gone, area_changed && area.is_some())
    };
    for l in gone {
        destroy(app, l.id, l.hwnd);
    }
    let area_now = lock(&webs.inner).area;
    if let Some(area) = area_now {
        for (index, w) in wanted.iter().enumerate() {
            let Some(url) = parse_url(&w.url) else {
                continue;
            };
            let existing = {
                let g = lock(&webs.inner);
                g.live.iter().find(|l| l.id == w.id).map(|l| {
                    (
                        l.url.clone(),
                        l.volume,
                        l.pos,
                        l.size,
                        l.scale,
                        l.dirty.is_some(),
                    )
                })
            };
            match existing {
                None => {
                    let scale = app
                        .monitor_from_point(f64::from(area.x), f64::from(area.y))
                        .ok()
                        .flatten()
                        .map_or(1.0, |m| m.scale_factor());
                    let rect = place(area, w, index, scale);
                    if let Some((scale, hwnd)) = create(app, &webs, w, url.clone(), rect) {
                        let rect = place(area, w, index, scale);
                        if let Some(win) = app.get_window(&window_label(w.id)) {
                            let _ = win.set_position(PhysicalPosition::new(rect.0, rect.1));
                            let _ = win.set_size(PhysicalSize::new(rect.2, rect.3));
                        }
                        lock(&webs.inner).live.push(Live {
                            id: w.id,
                            url: url.to_string(),
                            volume: w.volume,
                            pos: w.pos,
                            size: (w.width, w.height),
                            open: w.pinned,
                            key_was: false,
                            shown: false,
                            hover: false,
                            rect,
                            scale,
                            hwnd,
                            title: String::new(),
                            dirty: None,
                        });
                    }
                }
                Some((cur, volume, pos, size, scale, dirty)) => {
                    if cur != url.as_str() {
                        if let Some(p) = app.get_webview(&page_label(w.id)) {
                            let _ = p.navigate(url.clone());
                        }
                        if let Some(l) = lock(&webs.inner).find(w.id) {
                            l.url = url.to_string();
                        }
                    }
                    if volume != w.volume {
                        if let Some(l) = lock(&webs.inner).find(w.id) {
                            l.volume = w.volume;
                        }
                        apply_volume(app, w.id, w.volume);
                    }
                    // Mudou nas configurações (ou a tela do jogo mudou): põe no lugar. Arrastando,
                    // quem manda é o jogador até gravar.
                    if !dirty && (area_changed || pos != w.pos || size != (w.width, w.height)) {
                        let rect = place(area, w, index, scale);
                        if let Some(win) = app.get_window(&window_label(w.id)) {
                            let _ = win.set_position(PhysicalPosition::new(rect.0, rect.1));
                            let _ = win.set_size(PhysicalSize::new(rect.2, rect.3));
                        }
                        if let Some(l) = lock(&webs.inner).find(w.id) {
                            l.pos = w.pos;
                            l.size = (w.width, w.height);
                            l.rect = rect;
                        }
                    }
                }
            }
            emit_bar(app, &webs, w.id);
        }
    }
    {
        let mut g = lock(&webs.inner);
        if area.is_none() {
            g.fg = false;
        }
    }
    refresh(app, &webs);
    let any = !lock(&webs.inner).live.is_empty();
    if any {
        start_thread(app, &webs);
    }
}

/// Configuração nova (salva na janela): muda as janelas abertas sem esperar a próxima volta da partida.
pub fn resync(app: &AppHandle, s: &OverlaySettings) {
    let Some(webs) = state(app) else { return };
    let (area, edit) = {
        let g = lock(&webs.inner);
        (g.area, g.edit)
    };
    if area.is_some() {
        sync(app, s, area, edit);
    }
}

/// Fecha todas as janelas (fim da partida ou do modo de ajuste).
pub fn stop(app: &AppHandle) {
    let Some(webs) = state(app) else { return };
    webs.thread.fetch_add(1, Ordering::SeqCst);
    let _run = lock(&webs.run);
    let live = {
        let mut g = lock(&webs.inner);
        g.area = None;
        g.fg = false;
        g.tab = false;
        std::mem::take(&mut g.live)
    };
    for l in live {
        destroy(app, l.id, l.hwnd);
    }
}

/// Mostra ou esconde cada janela: com o jogo (ou um widget) em primeiro plano, fixado ou aberto pela
/// tecla dele, ou com a tecla do placar; no modo de ajuste, todas.
fn refresh(app: &AppHandle, webs: &Webs) {
    let changes: Vec<(u32, isize, bool, bool)> = {
        let mut g = lock(&webs.inner);
        let (edit, fg, tab, area) = (g.edit, g.fg, g.tab, g.area.is_some());
        g.live
            .iter_mut()
            .filter_map(|l| {
                let show = area && (edit || (fg && (l.open || tab)));
                if show == l.shown {
                    return None;
                }
                l.shown = show;
                let unhover = !show && std::mem::take(&mut l.hover);
                Some((l.id, l.hwnd, show, unhover))
            })
            .collect()
    };
    for (id, hwnd, show, unhover) in changes {
        let Some(w) = app.get_window(&window_label(id)) else {
            continue;
        };
        if show {
            let _ = w.show();
            // Acima do overlay (que no modo de ajuste ganha o foco e sobe).
            win::raise(hwnd);
        } else {
            let _ = w.hide();
        }
        if unhover {
            let _ = w.set_ignore_cursor_events(true);
            let _ = w.set_focusable(false);
            emit_bar(app, webs, id);
        }
    }
}

fn start_thread(app: &AppHandle, webs: &Arc<Webs>) {
    let mut alive = THREAD.lock().unwrap_or_else(PoisonError::into_inner);
    let gen_now = webs.thread.load(Ordering::SeqCst);
    if *alive == Some(gen_now) {
        return;
    }
    *alive = Some(gen_now);
    let (app, webs) = (app.clone(), webs.clone());
    let spawned = std::thread::Builder::new().spawn(move || {
        while webs.thread.load(Ordering::SeqCst) == gen_now {
            poll(&app, &webs);
            std::thread::sleep(Duration::from_millis(30));
        }
    });
    if let Err(e) = spawned {
        eprintln!("[web] thread do mouse não abriu ({e})");
        *alive = None;
    }
}

/// Geração da thread que está rodando.
static THREAD: Mutex<Option<u64>> = Mutex::new(None);

/// Uma volta da thread: teclas, primeiro plano, mouse em cima e o que gravar.
fn poll(app: &AppHandle, webs: &Arc<Webs>) {
    const LEFT_BUTTON: u32 = 0x01;
    let _run = lock(&webs.run);
    let game = win::game_window();
    let front = win::foreground();
    // Outra janela veio para a frente (o overlay no modo de ajuste sobe com o clique): os widgets
    // voltam para cima dele.
    if front != webs.front.swap(front as i64, Ordering::Relaxed) as isize {
        raise_all();
    }
    let left = win::key_down(LEFT_BUTTON);
    let cursor = win::cursor();
    let mut save = Vec::new();
    let (hover_off, hover_on) = {
        let mut g = lock(&webs.inner);
        g.fg = g.edit || (game != 0 && front == game) || is_ours(front);
        let tab = g.fg && win::key_down(g.key);
        g.tab = tab;
        let fg = g.fg;
        let keys: Vec<(u32, u32, u8)> = g
            .config
            .iter()
            .map(|w| (w.id, w.hotkey, w.hotkey_mods))
            .collect();
        for (id, vk, mods) in keys {
            let down = fg && hotkey_down(vk, mods);
            if let Some(l) = g.find(id) {
                if down && !l.key_was {
                    l.open = !l.open;
                }
                l.key_was = down;
            }
        }
        // Mouse: o widget de cima (o último) que tem o cursor; arrastando, fica o que estava.
        let held = g.live.iter().find(|l| l.hover && left).map(|l| l.id);
        let under = held.or_else(|| {
            let (cx, cy) = cursor?;
            g.live
                .iter()
                .rev()
                .find(|l| {
                    l.shown
                        && cx >= l.rect.0
                        && cy >= l.rect.1
                        && i64::from(cx) < i64::from(l.rect.0) + i64::from(l.rect.2)
                        && i64::from(cy) < i64::from(l.rect.1) + i64::from(l.rect.3)
                })
                .map(|l| l.id)
        });
        let mut off = Vec::new();
        let mut on = None;
        for l in &mut g.live {
            let want = under == Some(l.id);
            if want != l.hover {
                l.hover = want;
                if want {
                    on = Some(l.id);
                } else {
                    off.push((l.id, l.hwnd));
                }
            }
        }
        // Parou de arrastar: grava.
        if let Some(area) = g.area {
            for l in &mut g.live {
                if l.dirty.is_some_and(|t| t.elapsed() >= SAVE_AFTER) && !left {
                    l.dirty = None;
                    let (pos, w, h) = geometry(area, l.rect, l.scale);
                    l.pos = Some(pos);
                    l.size = (w, h);
                    save.push((l.id, pos, w, h));
                }
            }
            for (id, pos, w, h) in &save {
                if let Some(c) = g.config.iter_mut().find(|c| c.id == *id) {
                    c.pos = Some(*pos);
                    c.width = *w;
                    c.height = *h;
                }
            }
        }
        (off, on)
    };
    refresh(app, webs);
    for (id, hwnd) in hover_off {
        if let Some(w) = app.get_window(&window_label(id)) {
            let _ = w.set_ignore_cursor_events(true);
            let _ = w.set_focusable(false);
        }
        // O widget ficou com o foco: o jogo volta para o primeiro plano.
        if hwnd != 0 && win::foreground() == hwnd && game != 0 {
            win::activate(game);
        }
        emit_bar(app, webs, id);
    }
    if let Some(id) = hover_on {
        let hwnd = lock(&webs.inner).find(id).map_or(0, |l| l.hwnd);
        win::raise(hwnd);
        if let Some(w) = app.get_window(&window_label(id)) {
            let _ = w.set_focusable(true);
            let _ = w.set_ignore_cursor_events(false);
        }
        emit_bar(app, webs, id);
    }
    if !save.is_empty() {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            update_settings(&app, |list| {
                for (id, pos, w, h) in &save {
                    if let Some(c) = list.iter_mut().find(|c| c.id == *id) {
                        c.pos = Some(*pos);
                        c.width = *w;
                        c.height = *h;
                    }
                }
            })
            .await;
        });
    }
}

/// Muda os widgets nas configurações, grava e avisa a janela principal (o formulário dela tem uma
/// cópia). Devolve a lista nova.
async fn update_settings(
    app: &AppHandle,
    f: impl FnOnce(&mut Vec<WebWidget>),
) -> Option<Vec<WebWidget>> {
    let shared = app.try_state::<Arc<Shared>>()?.inner().clone();
    let list = {
        let mut s = shared.settings.lock().await;
        f(&mut s.overlay.webs);
        if let Err(e) = s.save(&shared.settings_path) {
            eprintln!("[web] não deu para gravar as configurações: {e}");
        }
        s.overlay.webs.clone()
    };
    let _ = app.emit_to(crate::main_window::MAIN, "web-widgets", &list);
    Some(list)
}

/// Estado da barra, pedido quando ela carrega.
#[tauri::command]
pub fn web_state(app: AppHandle, id: u32) -> Option<BarState> {
    let webs = state(&app)?;
    lock(&webs.inner).bar_state(id)
}

/// Fixar (ou só com o placar) e volume, pela barra do widget.
#[tauri::command]
pub async fn web_set(
    app: AppHandle,
    id: u32,
    pinned: Option<bool>,
    volume: Option<u8>,
) -> Result<(), String> {
    let webs = state(&app).ok_or("iniciando")?;
    let volume = volume.map(|v| v.min(100));
    {
        let mut g = lock(&webs.inner);
        if let Some(c) = g.config.iter_mut().find(|c| c.id == id) {
            if let Some(p) = pinned {
                c.pinned = p;
            }
            if let Some(v) = volume {
                c.volume = v;
            }
        }
        if let Some(l) = g.find(id) {
            if let Some(p) = pinned {
                l.open = p;
            }
            if let Some(v) = volume {
                l.volume = v;
            }
        }
    }
    if let Some(v) = volume {
        apply_volume(&app, id, v);
    }
    emit_bar(&app, &webs, id);
    update_settings(&app, |list| {
        if let Some(c) = list.iter_mut().find(|c| c.id == id) {
            if let Some(p) = pinned {
                c.pinned = p;
            }
            if let Some(v) = volume {
                c.volume = v;
            }
        }
    })
    .await
    .ok_or("iniciando")?;
    Ok(())
}

/// Botões da barra: voltar, início (o endereço fixo), recarregar e esconder (até a tecla dele ou a do
/// placar).
#[tauri::command]
pub fn web_action(app: AppHandle, id: u32, action: String) -> Result<(), String> {
    let webs = state(&app).ok_or("iniciando")?;
    let page = app.get_webview(&page_label(id)).ok_or("widget fechado")?;
    match action.as_str() {
        "back" => page.eval("history.back()").map_err(|e| e.to_string()),
        "reload" => page.reload().map_err(|e| e.to_string()),
        "home" => {
            let url = lock(&webs.inner).find(id).map(|l| l.url.clone());
            let url = url.and_then(|u| parse_url(&u)).ok_or("endereço inválido")?;
            page.navigate(url).map_err(|e| e.to_string())
        }
        "hide" => {
            if let Some(l) = lock(&webs.inner).find(id) {
                l.open = false;
            }
            refresh(&app, &webs);
            Ok(())
        }
        _ => Err(format!("ação desconhecida: {action}")),
    }
}

/// Lista nova vinda das configurações: valores limpos, endereços normalizados e o que só a barra muda
/// (a posição arrastada) mantido.
pub fn merge(new: &mut Vec<WebWidget>, cur: &[WebWidget]) {
    crate::settings::clean_webs(new);
    for w in new.iter_mut() {
        if let Some(url) = parse_url(&w.url) {
            w.url = url.to_string();
        }
        if let Some(c) = cur.iter().find(|c| c.id == w.id) {
            w.pos = c.pos;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_web_addresses_outside_the_app() {
        assert_eq!(
            parse_url("open.spotify.com").map(|u| u.to_string()),
            Some("https://open.spotify.com/".into())
        );
        assert!(parse_url("http://twitch.tv/x").is_some());
        // O próprio app e os protocolos dele (`http://tauri.localhost`, `http://lcu.localhost`).
        for bad in [
            "http://tauri.localhost/",
            "http://ipc.localhost/x",
            "lcu.localhost/splash/1",
            "http://LOCALHOST:1420",
            "http://localhost./",
            "file:///C:/x",
            "javascript:alert(1)",
            "https://user:pw@site.com",
            "data:text/html,oi",
            "",
            "a b",
        ] {
            assert!(parse_url(bad).is_none(), "{bad}");
        }
        assert!(!allowed(&Url::parse("tauri://localhost/").unwrap()));
    }

    #[test]
    fn place_and_geometry_round_trip() {
        let area = GameRect {
            x: 100,
            y: 0,
            w: 2560,
            h: 1440,
            foreground: true,
        };
        let w = WebWidget {
            pos: Some((0.5, 0.25)),
            width: 400,
            height: 300,
            ..Default::default()
        };
        let rect = place(area, &w, 0, 1.5);
        assert_eq!(rect, (1380, 360, 600, 492));
        assert_eq!(geometry(area, rect, 1.5), ((0.5, 0.25), 400, 300));
        // Fora da tela volta para dentro.
        let far = WebWidget {
            pos: Some((1.0, 1.0)),
            ..w
        };
        let r = place(area, &far, 0, 1.0);
        assert_eq!((r.0 + r.2 as i32, r.1 + r.3 as i32), (2660, 1440));
    }

    #[test]
    fn volume_script_has_the_start_value() {
        assert!(volume_script(35).contains("let k = 0.35;"));
        assert!(volume_script(200).contains("let k = 1.00;"));
    }

    #[test]
    fn merge_keeps_the_dragged_position() {
        let cur = vec![WebWidget {
            id: 2,
            pos: Some((0.1, 0.2)),
            ..Default::default()
        }];
        let mut new = vec![
            WebWidget {
                id: 2,
                url: "youtube.com".into(),
                pos: None,
                ..Default::default()
            },
            WebWidget::default(),
        ];
        merge(&mut new, &cur);
        assert_eq!(new[0].pos, Some((0.1, 0.2)));
        assert_eq!(new[0].url, "https://youtube.com/");
        assert_eq!(new[1].id, 3);
    }
}
