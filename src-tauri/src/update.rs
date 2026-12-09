//! Atualização pelo GitHub Releases (`tauri-plugin-updater`).
//!
//! Procura versão nova uns segundos depois de abrir, a cada 15 min e quando a janela ganha foco
//! (no máximo uma vez a cada 2 min; configuração `checkUpdates`), para o aviso aparecer logo que a
//! release sai. Avisa na janela (evento `update-available`) e no menu da bandeja, e **só instala quando o
//! usuário clica**. O instalador baixado é conferido pela assinatura do updater (chave pública em
//! `tauri.conf.json`, a privada fica só no secret do GitHub Actions) antes de rodar. No Windows o
//! plugin roda o instalador em modo `passive` (barra de progresso, sem perguntas), fecha o app e o
//! instalador abre a versão nova no fim.
//!
//! A consulta é um GET de `latest.json` no GitHub; não manda nada além da requisição em si.

use crate::app::Shared;
use serde::Serialize;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, Window, WindowEvent};
use tauri_plugin_updater::{Update, UpdaterExt};
use tokio::sync::Mutex;

const FIRST_CHECK: Duration = Duration::from_secs(8);
const EVERY: Duration = Duration::from_secs(15 * 60);
/// Foco na janela consulta de novo, mas não mais que uma vez neste intervalo.
const ON_FOCUS_AFTER: Duration = Duration::from_secs(2 * 60);
const RELEASES: &str = "https://github.com/nickmaglowsch/lobby-companion/releases";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInfo {
    pub version: String,
    pub current: String,
    /// Notas da release (markdown), se vierem no `latest.json`.
    pub notes: Option<String>,
    /// Página da release no GitHub, para ler as novidades.
    pub url: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub downloaded: u64,
    pub total: Option<u64>,
}

/// Atualização encontrada na última consulta (a que o botão instala).
#[derive(Default)]
pub struct Pending {
    update: Mutex<Option<Update>>,
    /// Um download por vez: dois cliques não rodam dois instaladores.
    installing: AtomicBool,
    /// Quando foi a última consulta (para o foco não repetir a do laço).
    last_check: std::sync::Mutex<Option<Instant>>,
}

/// Já passou tempo suficiente desde a última consulta?
fn due(last: Option<Instant>, now: Instant, min: Duration) -> bool {
    last.is_none_or(|t| now.saturating_duration_since(t) >= min)
}

/// Marca a consulta agora, se já for hora (assim duas chamadas juntas não consultam duas vezes).
fn claim(pending: &Pending, min: Duration) -> bool {
    let mut last = pending.last_check.lock().unwrap_or_else(|e| e.into_inner());
    let now = Instant::now();
    if due(*last, now, min) {
        *last = Some(now);
        true
    } else {
        false
    }
}

pub fn release_url(version: &str) -> String {
    format!("{RELEASES}/tag/v{}", version.trim_start_matches('v'))
}

fn info(u: &Update) -> UpdateInfo {
    UpdateInfo {
        version: u.version.clone(),
        current: u.current_version.clone(),
        notes: u.body.clone().filter(|b| !b.trim().is_empty()),
        url: release_url(&u.version),
    }
}

/// Consulta o GitHub agora. Guarda o resultado, avisa a janela e a bandeja.
pub async fn check(app: &AppHandle) -> Result<Option<UpdateInfo>, String> {
    *app.state::<Pending>()
        .last_check
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = Some(Instant::now());
    let update = app
        .updater()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(|e| crate::t!("update.checkFailed", error = e))?;
    let found = update.as_ref().map(info);
    *app.state::<Pending>().update.lock().await = update;
    crate::set_tray_update(app, found.as_ref().map(|i| i.version.as_str()));
    if let Some(i) = &found {
        let _ = app.emit("update-available", i);
    }
    Ok(found)
}

pub async fn pending(app: &AppHandle) -> Option<UpdateInfo> {
    app.state::<Pending>()
        .update
        .lock()
        .await
        .as_ref()
        .map(info)
}

async fn enabled(app: &AppHandle) -> bool {
    app.state::<Arc<Shared>>()
        .settings
        .lock()
        .await
        .check_updates
}

/// Laço da bandeja: consulta ao abrir e a cada 15 min, se a configuração deixar. Erro de rede é
/// silencioso (tenta de novo na próxima volta).
pub async fn watcher(app: AppHandle) {
    tokio::time::sleep(FIRST_CHECK).await;
    loop {
        if enabled(&app).await {
            let _ = check(&app).await;
        }
        tokio::time::sleep(EVERY).await;
    }
}

/// A janela principal ganhou foco: consulta de novo se a última foi há mais de `ON_FOCUS_AFTER`,
/// para quem volta ao app ver a versão que acabou de sair.
pub fn on_window_event(window: &Window, event: &WindowEvent) {
    if window.label() != crate::main_window::MAIN || !matches!(event, WindowEvent::Focused(true)) {
        return;
    }
    let app = window.app_handle().clone();
    if app.try_state::<Arc<Shared>>().is_none() {
        return; // ainda iniciando: o laço faz a primeira consulta
    }
    tauri::async_runtime::spawn(async move {
        if enabled(&app).await && claim(&app.state::<Pending>(), ON_FOCUS_AFTER) {
            let _ = check(&app).await;
        }
    });
}

/// Baixa, confere a assinatura e roda o instalador. No Windows o processo termina aqui
/// (o instalador reabre o app); só volta se der erro.
pub async fn install(app: &AppHandle) -> Result<(), String> {
    let pending = app.state::<Pending>();
    let update = pending
        .update
        .lock()
        .await
        .clone()
        .ok_or_else(|| crate::t!("update.none"))?;
    // Já baixando (clique duplo, janela e bandeja): o primeiro segue e mostra o progresso.
    if pending.installing.swap(true, Ordering::AcqRel) {
        return Ok(());
    }
    let emitter = app.clone();
    let mut downloaded: u64 = 0;
    let result = update
        .download_and_install(
            move |chunk, total| {
                downloaded += chunk as u64;
                let _ = emitter.emit("update-progress", Progress { downloaded, total });
            },
            || {},
        )
        .await;
    if let Err(e) = result {
        pending.installing.store(false, Ordering::Release);
        return Err(crate::t!("update.failed", error = e));
    }
    // Fora do Windows o plugin não reinicia sozinho.
    app.restart()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_url_points_to_the_tag() {
        assert_eq!(
            release_url("0.4.0"),
            "https://github.com/nickmaglowsch/lobby-companion/releases/tag/v0.4.0"
        );
        assert_eq!(release_url("v0.4.0"), release_url("0.4.0"));
    }

    #[test]
    fn focus_checks_again_only_after_the_interval() {
        let now = Instant::now();
        assert!(due(None, now, ON_FOCUS_AFTER));
        assert!(!due(Some(now), now, ON_FOCUS_AFTER));
        assert!(due(Some(now), now + ON_FOCUS_AFTER, ON_FOCUS_AFTER));
    }

    #[test]
    fn two_claims_at_once_check_only_once() {
        let p = Pending::default();
        assert!(claim(&p, ON_FOCUS_AFTER));
        assert!(!claim(&p, ON_FOCUS_AFTER));
    }

    #[test]
    fn new_versions_are_noticed_within_minutes() {
        assert!(EVERY <= Duration::from_secs(15 * 60));
    }
}
