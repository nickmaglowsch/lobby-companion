//! Janela principal: nasce uma vez e depois só aparece e some.
//!
//! Antes, o X destruía o WebView e a bandeja criava outro: a cada abertura o WebView2 nascia de novo,
//! carregava a página, o tema e os dados, e a janela ficava ~0,5–1 s vazia. Agora o X só esconde
//! (`hide_on_close`), e abrir pela bandeja é mostrar de novo, já com o estado em dia (os eventos
//! continuam chegando com ela escondida). Escondida, a página para de desenhar e o WebView2 é
//! avisado para gastar pouca memória (`background`). Escondida há `RELEASE_AFTER` com o cliente do
//! LoL fechado, ela é destruída para devolver a memória (o app volta a ser só a bandeja); a próxima
//! abertura cria de novo.
//!
//! Na primeira vez a janela nasce escondida e com o fundo do tema, e só aparece quando a página
//! avisa que desenhou (`main_ready`), ou depois de `REVEAL_AFTER` se o aviso não vier.

use crate::app::Shared;
use crate::settings::Settings;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;
use tauri::{
    AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, Window, WindowEvent,
};

pub const MAIN: &str = "main";

/// Sem o aviso da página (erro no carregamento), a janela aparece assim mesmo.
const REVEAL_AFTER: Duration = Duration::from_millis(2500);

/// Fundo enquanto a página não desenha: o `--bg` padrão do tema (em vez do branco do WebView2).
const BACKGROUND: tauri::window::Color = tauri::window::Color(1, 10, 19, 255);

/// Escondida há tanto tempo e sem o cliente do LoL aberto: a janela é destruída.
const RELEASE_AFTER: Duration = Duration::from_secs(20 * 60);

/// Muda a cada vez que a janela some ou aparece: a contagem para destruir só vale para o mesmo sumiço.
static HIDDEN: AtomicU64 = AtomicU64::new(0);

/// A página da janela atual já desenhou (até lá, quem pede para abrir espera o aviso).
static READY: AtomicBool = AtomicBool::new(false);

/// Tamanho da janela pelo layout escolhido. Lê a cópia atômica do layout: com `try_lock` nas
/// configurações, a janela abria no tamanho padrão quando outra tarefa as estava lendo.
fn window_size(app: &AppHandle) -> (f64, f64, f64, f64) {
    let Some(shared) = app.try_state::<Arc<Shared>>() else {
        return Settings::window_size_for(false, None);
    };
    let theme = *shared.theme_size.lock().unwrap_or_else(|e| e.into_inner());
    Settings::window_size_for(shared.classic_layout.load(Ordering::Relaxed), theme)
}

/// Troca o tamanho da janela aberta quando o layout muda.
pub fn apply_window_size(app: &AppHandle, size: (f64, f64, f64, f64)) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(w) = handle.get_webview_window(MAIN) {
            let (width, height, min_w, min_h) = size;
            let _ = w.set_min_size(Some(tauri::LogicalSize::new(min_w, min_h)));
            let _ = w.set_size(tauri::LogicalSize::new(width, height));
        }
    });
}

/// Abre (ou traz para frente) a janela no tamanho do layout (cria só na primeira vez, depois só mostra).
pub fn show_main(app: &AppHandle) {
    show(app, window_size(app));
}

/// Abre (ou traz para frente) a janela. Cria o WebView só na primeira vez.
fn show(app: &AppHandle, size: (f64, f64, f64, f64)) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(w) = handle.get_webview_window(MAIN) {
            // Ainda carregando: aparece sozinha no `main_ready`.
            if READY.load(Ordering::SeqCst) {
                front(&w);
            }
            return;
        }
        READY.store(false, Ordering::SeqCst);
        let (width, height, min_w, min_h) = size;
        let built = WebviewWindowBuilder::new(&handle, MAIN, WebviewUrl::App("index.html".into()))
            .title("Lobby Companion")
            .inner_size(width, height)
            .min_inner_size(min_w, min_h)
            // Sem a moldura do Windows: a barra do topo da janela faz o papel dela (arrasto e
            // botões, `WindowControls.svelte`). A sombra mantém a borda e os cantos redondos do 11.
            .decorations(false)
            .shadow(true)
            .visible(false)
            .background_color(BACKGROUND)
            .build();
        if built.is_ok() {
            let handle = handle.clone();
            tauri::async_runtime::spawn(async move {
                tokio::time::sleep(REVEAL_AFTER).await;
                reveal(&handle);
            });
        }
    });
}

/// A página desenhou (ou desistiu de esperar): mostra a janela que nasceu escondida.
pub fn reveal(app: &AppHandle) {
    if READY.swap(true, Ordering::SeqCst) {
        return;
    }
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(w) = handle.get_webview_window(MAIN) {
            front(&w);
        }
    });
}

fn front(w: &WebviewWindow) {
    HIDDEN.fetch_add(1, Ordering::SeqCst);
    background(w, false);
    let _ = w.unminimize();
    let _ = w.show();
    let _ = w.set_focus();
}

/// O X (e o botão de fechar da janela) só esconde: o app continua na bandeja e a próxima abertura é
/// imediata. "Sair" no menu da bandeja encerra de verdade (não passa por aqui).
pub fn hide_on_close(window: &Window, event: &WindowEvent) {
    if window.label() != MAIN {
        return;
    }
    if let WindowEvent::CloseRequested { api, .. } = event {
        api.prevent_close();
        // Fechada antes de terminar de carregar: o aviso da página não a mostra de novo.
        READY.store(true, Ordering::SeqCst);
        let _ = window.hide();
        let app = window.app_handle();
        if let Some(w) = app.get_webview_window(MAIN) {
            background(&w, true);
        }
        let mine = HIDDEN.fetch_add(1, Ordering::SeqCst) + 1;
        tauri::async_runtime::spawn(release_later(app.clone(), mine));
    }
}

/// Destrói a janela escondida há `RELEASE_AFTER`, mas só com o cliente do LoL fechado (com ele aberto
/// a janela pode ser pedida a qualquer momento: seleção, fim de partida, bandeja).
async fn release_later(app: AppHandle, mine: u64) {
    tokio::time::sleep(RELEASE_AFTER).await;
    loop {
        if HIDDEN.load(Ordering::SeqCst) != mine {
            return; // apareceu de novo (ou sumiu outra vez: aquela contagem cuida)
        }
        let connected = match app.try_state::<Arc<Shared>>() {
            Some(shared) => shared.lcu.read().await.is_some(),
            None => true,
        };
        if !connected {
            let handle = app.clone();
            let _ = app.run_on_main_thread(move || {
                if HIDDEN.load(Ordering::SeqCst) == mine
                    && let Some(w) = handle.get_webview_window(MAIN)
                    && !w.is_visible().unwrap_or(true)
                {
                    let _ = w.destroy();
                }
            });
            return;
        }
        tokio::time::sleep(Duration::from_secs(60)).await;
    }
}

/// Janela escondida: a página deixa de desenhar (`IsVisible`; os eventos continuam chegando) e o
/// WebView2 é avisado para gastar pouca memória. Ao aparecer, tudo volta ao normal.
#[cfg(windows)]
fn background(w: &WebviewWindow, hidden: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
        ICoreWebView2_19,
    };
    use windows::core::Interface;
    let _ = w.with_webview(move |wv| {
        let level = if hidden {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
        } else {
            COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
        };
        let controller = wv.controller();
        // SAFETY: chamadas COM no WebView2 desta janela, na thread dele (`with_webview`); uma versão
        // antiga do runtime sem a interface 19 só não recebe a dica de memória.
        unsafe {
            let _ = controller.SetIsVisible(!hidden);
            if let Ok(core) = controller.CoreWebView2()
                && let Ok(core) = core.cast::<ICoreWebView2_19>()
            {
                let _ = core.SetMemoryUsageTargetLevel(level);
            }
        }
    });
}

#[cfg(not(windows))]
fn background(_: &WebviewWindow, _: bool) {}
