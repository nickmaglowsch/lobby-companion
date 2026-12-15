//! Cartas oferecidas no ARAM: Desordem, lidas da tela do jogo (`offer.rs`) numa thread própria.

use super::OverlayState;
#[cfg(windows)]
use super::{LABEL, lock};
use crate::app::Shared;
#[cfg(windows)]
use crate::win32::{self as win, GameRect};
use std::sync::Arc;
#[cfg(windows)]
use std::sync::atomic::Ordering;
#[cfg(windows)]
use std::time::Duration;
use tauri::AppHandle;
#[cfg(windows)]
use tauri::Emitter;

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

/// Começa a leitura das cartas oferecidas desta partida: roda em outra thread, só quando há o que ler
/// (`scan`).
pub(super) async fn start(app: &AppHandle, shared: &Shared, st: &Arc<OverlayState>, session: u32) {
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
