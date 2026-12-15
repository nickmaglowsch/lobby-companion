//! Tecla do placar e Alt+clique dos feitiços, numa thread própria. Só leitura do estado do teclado
//! e do mouse (`GetAsyncKeyState`, `GetCursorPos`): o jogo recebe a tecla e o clique igual.

use super::{LABEL, OverlayState, grabs_mouse, is_overlay, lock};
use crate::win32 as win;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

/// Tecla do placar: lida a cada 30 ms em outra thread (o laço principal é de 1 s); com o placar
/// aberto, a cada 10 ms, para não perder o Alt+clique (só leitura: o jogo recebe o clique igual).
/// A thread sai quando a sessão muda (fim da partida ou laço recomeçado).
pub(super) fn watch_scoreboard(app: &AppHandle, st: &Arc<OverlayState>, session: u32) {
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
