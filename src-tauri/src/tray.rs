//! Ícone e menu da bandeja (o app fica nela com a janela fechada).

use crate::main_window::show_main;
use crate::{overlay, t, themes, update};
use std::sync::Arc;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

/// Menu da bandeja; com versão nova, o primeiro item avisa (e abre a janela, onde fica o botão).
fn tray_menu(app: &AppHandle, update: Option<&str>) -> tauri::Result<Menu<tauri::Wry>> {
    let open = MenuItem::with_id(app, "open", t!("tray.open"), true, None::<&str>)?;
    let edit = MenuItem::with_id(
        app,
        "overlay_edit",
        t!("tray.overlayEdit"),
        true,
        None::<&str>,
    )?;
    let themes = MenuItem::with_id(app, "themes", t!("tray.themes"), true, None::<&str>)?;
    let reset = MenuItem::with_id(
        app,
        "theme_reset",
        t!("tray.themeReset"),
        true,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, "quit", t!("tray.quit"), true, None::<&str>)?;
    match update {
        Some(v) => {
            let label = t!("tray.update", version = v.trim_start_matches('v'));
            let up = MenuItem::with_id(app, "update", label, true, None::<&str>)?;
            Menu::with_items(app, &[&up, &open, &edit, &themes, &reset, &quit])
        }
        None => Menu::with_items(app, &[&open, &edit, &themes, &reset, &quit]),
    }
}

/// Mostra (ou tira) o aviso de versão nova no menu e na dica da bandeja.
pub fn set_tray_update(app: &AppHandle, version: Option<&str>) {
    let Some(tray) = app.tray_by_id("tray") else {
        return;
    };
    if let Ok(menu) = tray_menu(app, version) {
        let _ = tray.set_menu(Some(menu));
    }
    let tip = match version {
        Some(v) => t!("tray.tipUpdate", version = v.trim_start_matches('v')),
        None => "Lobby Companion".into(),
    };
    let _ = tray.set_tooltip(Some(tip));
}

/// Menu e dica da bandeja no idioma atual (depois de trocar o idioma).
pub async fn refresh_tray(app: &AppHandle) {
    let version = update::pending(app).await.map(|u| u.version);
    set_tray_update(app, version.as_deref());
}

pub fn create_tray(app: &AppHandle) -> tauri::Result<()> {
    let menu = tray_menu(app, None)?;
    let mut tray = TrayIconBuilder::with_id("tray")
        .tooltip("Lobby Companion")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, ev| match ev.id().as_ref() {
            "open" | "update" => show_main(app),
            "overlay_edit" => {
                let on = app
                    .try_state::<Arc<overlay::OverlayState>>()
                    .is_some_and(|s| !s.editing());
                overlay::set_edit(app, on);
            }
            "themes" => themes::show_studio(app),
            "theme_reset" => themes::reset(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, ev| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = ev
            {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}
