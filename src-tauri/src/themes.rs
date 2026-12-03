//! Temas do usuário: um JSON por tema em `themes/` (ao lado de `settings.json`). Aqui só guardamos e
//! entregamos os arquivos: quem confere e aplica é a janela (`src/lib/theme/schema.ts`), sempre que
//! carrega, porque qualquer um pode pôr um arquivo na pasta.

use crate::app::Shared;
use crate::{MAIN, STUDIO, overlay, settings::Settings};
use serde::Serialize;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, Manager, State, WebviewUrl, WebviewWindowBuilder};

/// Tema padrão (o visual de sempre).
pub const DEFAULT: &str = "hextec";
/// Mesmo limite do `MAX_BYTES` da janela.
const MAX_BYTES: u64 = 3_000_000;
/// Temas lidos da pasta, no máximo.
const MAX_FILES: usize = 200;

/// Mesma regra do `ID` da janela: também é o nome do arquivo, então nada de caminho.
pub fn valid_id(id: &str) -> bool {
    (1..=40).contains(&id.len())
        && !id.starts_with('-')
        && id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        && !reserved(id)
}

/// Nomes que o Windows não deixa usar em arquivo ("con.json" também é o console).
fn reserved(id: &str) -> bool {
    matches!(id, "con" | "prn" | "aux" | "nul")
        || (id.len() == 4
            && (id.starts_with("com") || id.starts_with("lpt"))
            && id.as_bytes()[3].is_ascii_digit())
}

pub fn dir(settings_path: &Path) -> PathBuf {
    settings_path.with_file_name("themes")
}

fn file(dir: &Path, id: &str) -> Option<PathBuf> {
    valid_id(id).then(|| dir.join(format!("{id}.json")))
}

/// JSON de um arquivo; ilegível ou grande demais vira `null` (a janela mostra o erro).
fn read(path: &Path) -> Value {
    let small = std::fs::metadata(path).is_ok_and(|m| m.is_file() && m.len() <= MAX_BYTES);
    if !small {
        return Value::Null;
    }
    let Ok(bytes) = std::fs::read(path) else {
        return Value::Null;
    };
    // Editores do Windows gravam com BOM.
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes);
    serde_json::from_slice(bytes).unwrap_or(Value::Null)
}

#[derive(Debug, Serialize)]
pub struct Entry {
    /// Nome do arquivo, sem o `.json`.
    pub file: String,
    pub theme: Value,
}

pub fn list(dir: &Path) -> Vec<Entry> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<Entry> = entries
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            let id = path.file_stem()?.to_str()?.to_string();
            let json = path.extension().is_some_and(|x| x == "json");
            (json && valid_id(&id)).then_some((id, path))
        })
        .take(MAX_FILES)
        .map(|(file, path)| Entry {
            file,
            theme: read(&path),
        })
        .collect();
    out.sort_by(|a, b| a.file.cmp(&b.file));
    out
}

pub fn save(dir: &Path, id: &str, theme: &Value) -> Result<(), String> {
    let path = file(dir, id).ok_or_else(|| crate::t!("themes.badId"))?;
    if !theme.is_object() || theme.get("id").and_then(Value::as_str) != Some(id) {
        return Err(crate::t!("themes.badId"));
    }
    let bytes = serde_json::to_vec_pretty(theme).map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(crate::t!("themes.tooBig"));
    }
    crate::assets::write_atomic(&path, &bytes).map_err(|e| e.to_string())
}

/// Nome de um arquivo exportado: só o que o estúdio gera, e sempre dentro de Downloads.
fn export_name(name: &str) -> Option<&str> {
    let id = name
        .strip_suffix(".lctheme.json")
        .or_else(|| name.strip_suffix(".zip"))?;
    valid_id(id).then_some(name)
}

/// Caminho livre na pasta: "tema.lctheme.json", "tema (2).lctheme.json"…
fn free_path(dir: &Path, name: &str) -> PathBuf {
    let (stem, ext) = name.split_once('.').unwrap_or((name, ""));
    (1..1000)
        .map(|n| match n {
            1 => dir.join(name),
            n => dir.join(format!("{stem} ({n}).{ext}")),
        })
        .find(|p| !p.exists())
        .unwrap_or_else(|| dir.join(name))
}

#[derive(Serialize)]
pub struct Active {
    id: String,
    theme: Value,
}

#[tauri::command]
pub async fn active_theme(shared: State<'_, Arc<Shared>>) -> Result<Active, String> {
    let id = shared.settings.lock().await.theme.clone();
    let theme = file(&dir(&shared.settings_path), &id).map_or(Value::Null, |p| read(&p));
    Ok(Active { id, theme })
}

#[tauri::command]
pub async fn list_themes(shared: State<'_, Arc<Shared>>) -> Result<Vec<Entry>, String> {
    Ok(list(&dir(&shared.settings_path)))
}

/// Grava (por cima, se já existir) um tema do usuário. Se é o que está em uso, as janelas trocam na hora.
#[tauri::command]
pub async fn save_theme(
    app: AppHandle,
    shared: State<'_, Arc<Shared>>,
    id: String,
    theme: Value,
) -> Result<(), String> {
    save(&dir(&shared.settings_path), &id, &theme)?;
    if shared.settings.lock().await.theme == id {
        notify(&app);
    }
    Ok(())
}

#[tauri::command]
pub async fn delete_theme(
    app: AppHandle,
    shared: State<'_, Arc<Shared>>,
    id: String,
) -> Result<(), String> {
    let path = file(&dir(&shared.settings_path), &id).ok_or_else(|| crate::t!("themes.badId"))?;
    std::fs::remove_file(path).map_err(|e| e.to_string())?;
    if shared.settings.lock().await.theme == id {
        choose(&app, &shared, DEFAULT.into(), None).await?;
    }
    Ok(())
}

#[tauri::command]
pub async fn choose_theme(
    app: AppHandle,
    shared: State<'_, Arc<Shared>>,
    id: String,
    size: Option<(f64, f64)>,
) -> Result<(), String> {
    if !valid_id(&id) {
        return Err(crate::t!("themes.badId"));
    }
    choose(&app, &shared, id, size).await
}

/// Troca o tema, o tamanho da janela que ele pede e avisa as janelas abertas.
pub async fn choose(
    app: &AppHandle,
    shared: &Arc<Shared>,
    id: String,
    size: Option<(f64, f64)>,
) -> Result<(), String> {
    let mut s = shared.settings.lock().await;
    let before = s.window_size();
    s.theme = id;
    s.theme_size = size.map(Settings::clamp_size);
    s.save(&shared.settings_path).map_err(|e| e.to_string())?;
    let after = s.window_size();
    shared.store_window(&s);
    drop(s);
    if before != after {
        crate::apply_window_size(app, after);
    }
    notify(app);
    Ok(())
}

/// Volta ao tema padrão (item da bandeja): a saída quando um tema deixa a janela ilegível.
pub fn reset(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Some(shared) = app.try_state::<Arc<Shared>>().map(|s| s.inner().clone()) {
            let _ = choose(&app, &shared, DEFAULT.into(), None).await;
        }
    });
}

pub(crate) fn notify(app: &AppHandle) {
    for label in [MAIN, overlay::LABEL, STUDIO] {
        let _ = app.emit_to(label, "theme", ());
    }
}

/// Janela do estúdio de temas (à parte: a da seleção é pequena e fecha quando a partida começa).
pub fn show_studio(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(w) = handle.get_webview_window(STUDIO) {
            let _ = w.unminimize();
            let _ = w.show();
            let _ = w.set_focus();
            return;
        }
        let _ = WebviewWindowBuilder::new(&handle, STUDIO, WebviewUrl::App("/#themes".into()))
            .title("Lobby Companion · Themes")
            .inner_size(1320.0, 820.0)
            .min_inner_size(980.0, 620.0)
            .build();
    });
}

/// `async` de propósito: um comando comum roda dentro do callback da WebView que chamou, e criar
/// outra WebView ali trava as duas (no Windows a janela nasce em `about:blank`).
#[tauri::command]
pub async fn open_studio(app: AppHandle) {
    show_studio(&app);
}

#[tauri::command]
pub async fn open_themes_folder(shared: State<'_, Arc<Shared>>) -> Result<(), String> {
    let dir = dir(&shared.settings_path);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    tauri_plugin_opener::open_path(&dir, None::<&str>).map_err(|e| e.to_string())
}

/// Grava em Downloads um arquivo que o estúdio montou (tema ou skill) e mostra no Explorer.
#[tauri::command]
pub async fn save_download(app: AppHandle, name: String, base64: String) -> Result<String, String> {
    use base64::Engine;
    let name = export_name(&name).ok_or_else(|| crate::t!("themes.badId"))?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(base64)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > 2 * MAX_BYTES {
        return Err(crate::t!("themes.tooBig"));
    }
    let dir = app.path().download_dir().map_err(|e| e.to_string())?;
    let path = free_path(&dir, name);
    crate::assets::write_atomic(&path, &bytes).map_err(|e| e.to_string())?;
    let _ = tauri_plugin_opener::reveal_item_in_dir(&path);
    Ok(path.display().to_string())
}

/// Volta as janelinhas do overlay às posições e tamanhos do tema (esquece os ajustados).
#[tauri::command]
pub async fn reset_overlay_pos(shared: State<'_, Arc<Shared>>) -> Result<(), String> {
    let mut s = shared.settings.lock().await;
    s.overlay.cs_pos = None;
    s.overlay.item_pos = None;
    s.overlay.cards_pos = None;
    s.overlay.spells_pos = None;
    s.overlay.scout_pos = None;
    s.overlay.goal_pos = None;
    s.overlay.sizes.clear();
    s.save(&shared.settings_path).map_err(|e| e.to_string())
}

/// Guarda o tamanho da janela para abrir sem esperar a trava das configurações.
impl Shared {
    pub fn store_window(&self, s: &Settings) {
        self.classic_layout.store(s.is_classic(), Ordering::Relaxed);
        *self.theme_size.lock().unwrap_or_else(|e| e.into_inner()) = s.theme_size;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lc-themes-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn ids_are_plain_file_names() {
        for ok in ["hextec", "a", "meu-tema-2", "0x"] {
            assert!(valid_id(ok), "{ok}");
        }
        let long = "a".repeat(41);
        for bad in [
            "", "-a", "A", "a b", "a.b", "../a", "a/b", "a\\b", "c:a", "con", "com1", "ç", &long,
        ] {
            assert!(!valid_id(bad), "{bad}");
        }
    }

    #[test]
    fn saves_lists_and_rejects() {
        let d = temp("save");
        save(&d, "b", &json!({"id": "b", "name": "B"})).unwrap();
        save(&d, "a", &json!({"id": "a"})).unwrap();
        assert!(save(&d, "../x", &json!({"id": "../x"})).is_err());
        // O id do arquivo é o do tema.
        assert!(save(&d, "c", &json!({"id": "b"})).is_err());
        assert!(save(&d, "c", &json!([])).is_err());
        let big = json!({"id": "c", "css": "x".repeat(3_100_000)});
        assert!(save(&d, "c", &big).is_err());
        // Posto à mão: com BOM, quebrado, e com nome que não vale.
        std::fs::write(d.join("bom.json"), b"\xef\xbb\xbf{\"id\":\"bom\"}").unwrap();
        std::fs::write(d.join("ruim.json"), b"{").unwrap();
        std::fs::write(d.join("Outro Tema.json"), b"{}").unwrap();
        std::fs::write(d.join("nota.txt"), b"{}").unwrap();
        let got = list(&d);
        let names: Vec<_> = got.iter().map(|e| e.file.as_str()).collect();
        assert_eq!(names, ["a", "b", "bom", "ruim"]);
        assert_eq!(got[2].theme["id"], "bom");
        assert!(got[3].theme.is_null());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn exports_never_leave_the_folder_or_overwrite() {
        assert!(export_name("meu-tema.lctheme.json").is_some());
        assert!(export_name("lobby-companion-theme.zip").is_some());
        for bad in [
            "a.exe", "a.json", "../a.zip", "a/b.zip", ".zip", "a.b.zip", "con.zip",
        ] {
            assert!(export_name(bad).is_none(), "{bad}");
        }
        let d = temp("free");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a.lctheme.json"), b"").unwrap();
        assert_eq!(
            free_path(&d, "a.lctheme.json"),
            d.join("a (2).lctheme.json")
        );
        assert_eq!(free_path(&d, "b.zip"), d.join("b.zip"));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
