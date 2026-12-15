//! Cópia do histórico (`backup.rs`): os comandos da seção nas configurações e os diálogos do Windows.

use crate::app::Shared;
use crate::backup;
use crate::main_window::MAIN;
use crate::settings::Settings;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::FilePath;

type Dialog = tauri_plugin_dialog::FileDialogBuilder<tauri::Wry>;

/// Código do problema da cópia do histórico para a janela (`backup.err.<código>`).
fn backup_error(p: backup::Problem) -> String {
    serde_json::to_value(p)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

/// Diálogo de arquivo do Windows na frente da janela principal.
fn backup_dialog(app: &AppHandle) -> Dialog {
    use tauri_plugin_dialog::DialogExt;
    let dialog = app.dialog().file();
    match app.get_webview_window(MAIN) {
        Some(w) => dialog.set_parent(&w),
        None => dialog,
    }
}

/// Abre o diálogo (`pick` escolhe qual: salvar, abrir arquivo, pasta) fora da thread do Tauri.
/// `None` = cancelou.
async fn pick_path(
    dialog: Dialog,
    pick: impl FnOnce(Dialog) -> Option<FilePath> + Send + 'static,
) -> Result<Option<PathBuf>, String> {
    let picked = tauri::async_runtime::spawn_blocking(move || pick(dialog))
        .await
        .map_err(|e| e.to_string())?;
    Ok(picked.and_then(|p| p.into_path().ok()))
}

/// Nome sugerido do arquivo exportado.
const EXPORT_NAME: &str = "lobby-companion-history.json";

/// Como está a cópia do histórico (seção nas configurações).
#[tauri::command]
pub async fn backup_status(shared: State<'_, Arc<Shared>>) -> Result<backup::Status, String> {
    Ok(shared.backup.status())
}

/// "Copiar agora": uma rodada na hora (pasta e nuvem, o que estiver ligado).
#[tauri::command]
pub async fn backup_now(
    app: AppHandle,
    shared: State<'_, Arc<Shared>>,
) -> Result<backup::Status, String> {
    let shared = shared.inner().clone();
    backup::sync(&app, &shared, true).await;
    Ok(shared.backup.status())
}

/// Exporta o histórico para um arquivo escolhido no diálogo do Windows. `false` = cancelou.
#[tauri::command]
pub async fn backup_export(app: AppHandle, shared: State<'_, Arc<Shared>>) -> Result<bool, String> {
    let dialog = backup_dialog(&app)
        .set_file_name(EXPORT_NAME)
        .add_filter("JSON", &["json"]);
    let Some(path) = pick_path(dialog, |d| d.blocking_save_file()).await? else {
        return Ok(false);
    };
    backup::export(&shared, &path).await.map_err(backup_error)?;
    Ok(true)
}

/// Importa um histórico (exportado ou de outro PC) e junta ao deste. `None` = cancelou; senão,
/// quantas partidas entraram.
#[tauri::command]
pub async fn backup_import(
    app: AppHandle,
    shared: State<'_, Arc<Shared>>,
) -> Result<Option<usize>, String> {
    let dialog = backup_dialog(&app).add_filter("JSON", &["json"]);
    let Some(path) = pick_path(dialog, |d| d.blocking_pick_file()).await? else {
        return Ok(None);
    };
    let added = backup::import(&shared, &path).await.map_err(backup_error)?;
    let _ = tauri::Emitter::emit_to(&app, MAIN, "career", ());
    Ok(Some(added))
}

/// Escolhe a pasta sincronizada (o diálogo abre no OneDrive, se houver) e faz a primeira rodada.
/// `None` = cancelou.
#[tauri::command]
pub async fn backup_choose_folder(
    app: AppHandle,
    shared: State<'_, Arc<Shared>>,
) -> Result<Option<Settings>, String> {
    let mut dialog = backup_dialog(&app);
    if let Some(dir) = backup::suggested_folder() {
        dialog = dialog.set_directory(dir);
    }
    let Some(dir) = pick_path(dialog, |d| d.blocking_pick_folder()).await? else {
        return Ok(None);
    };
    let dir = dir.to_string_lossy().into_owned();
    let settings = shared
        .edit_settings(|s| {
            s.backup_dir = dir;
            s.clone()
        })
        .await?;
    let shared = shared.inner().clone();
    backup::sync(&app, &shared, true).await;
    Ok(Some(settings))
}

/// Para de usar a pasta sincronizada (os arquivos ficam lá).
#[tauri::command]
pub async fn backup_clear_folder(shared: State<'_, Arc<Shared>>) -> Result<Settings, String> {
    shared
        .edit_settings(|s| {
            s.backup_dir.clear();
            s.clone()
        })
        .await
}

/// Apaga a cópia da nuvem e a chave da conta, e desliga a opção.
#[tauri::command]
pub async fn backup_forget_cloud(
    app: AppHandle,
    shared: State<'_, Arc<Shared>>,
) -> Result<Settings, String> {
    backup::forget_cloud(&shared).await.map_err(backup_error)?;
    let settings = shared
        .edit_settings(|s| {
            s.cloud_backup = false;
            s.clone()
        })
        .await?;
    let _ = tauri::Emitter::emit_to(&app, MAIN, "backup", ());
    Ok(settings)
}
