//! Ícones do cliente para a janela: memória, cópia em disco e o cliente, nessa ordem.

use super::Shared;
use crate::assets::Assets;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Arquivo do ícone na cópia em disco (nome só com letras, dígitos, `.`, `-` e `_`).
pub(super) fn icon_file(shared: &Shared, path: &str) -> PathBuf {
    let name: String = path
        .trim_start_matches("/lol-game-data/assets/")
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    shared.data_dir.join("icons").join(name)
}

pub(super) fn content_type(path: &str) -> &'static str {
    let ext = path.rsplit('.').next().unwrap_or_default();
    let is = |e: &str| ext.eq_ignore_ascii_case(e);
    if is("png") {
        "image/png"
    } else if is("jpg") || is("jpeg") {
        "image/jpeg"
    } else if is("svg") {
        "image/svg+xml"
    } else if is("webp") {
        "image/webp"
    } else {
        "application/octet-stream"
    }
}

/// Ícone no disco há mais que isto é baixado de novo em segundo plano (o cliente pode ter trocado
/// a arte num patch; o caminho continua o mesmo).
const ICON_STALE: Duration = Duration::from_secs(7 * 24 * 3600);

/// Ícones guardados na memória (os de campeões, itens, feitiços e runas cabem com folga).
const ICON_MEMORY: usize = 2000;

/// Baixa do cliente, um por vez, os ícones que a janela usa e ainda não estão no disco: runas e
/// árvores (o editor sem o cliente), campeões, feitiços e itens compráveis. Com eles no disco a
/// janela mostra tudo na hora, mesmo com o cliente ocupado ou fechado.
pub(super) async fn prefetch_icons(shared: &Shared, assets: &Assets) {
    for icon in assets.window_icons() {
        if !icon_file(shared, &icon).exists() && fetch_icon(shared, &icon).await.is_err() {
            return; // cliente fechou no meio: o resto fica para a próxima conexão
        }
    }
}

/// Ícones do cliente para a janela (`http://lcu.localhost/lol-game-data/assets/...`): da memória,
/// senão do disco (a cópia que o app guardou), senão do cliente, que também vai para o disco. Ler o
/// disco primeiro deixa a janela rápida com o cliente aberto (antes cada ícone fora da memória era
/// pedido ao cliente, que na seleção demora).
pub async fn fetch_icon(shared: &Shared, path: &str) -> Result<(Vec<u8>, String), String> {
    if let Some(id) = path.strip_prefix("/splash/") {
        return fetch_splash(shared, id.parse().map_err(|_| "campeão inválido")?).await;
    }
    if !path.starts_with("/lol-game-data/assets/") || path.contains("..") {
        return Err("caminho não permitido".into());
    }
    if let Some(hit) = shared.icons.lock().await.get(path) {
        return Ok(hit.clone());
    }
    let file = icon_file(shared, path);
    let got = match tokio::fs::read(&file).await {
        Ok(bytes) if !bytes.is_empty() => {
            if is_stale(&file).await {
                refresh_icon(shared, path, file);
            }
            (bytes, content_type(path).to_string())
        }
        _ => {
            let lcu = shared.lcu.read().await.clone().ok_or("cliente fechado")?;
            let got = lcu.get_bytes(path).await.map_err(|e| e.to_string())?;
            let _ = crate::assets::write_atomic(&file, &got.0);
            got
        }
    };
    remember_icon(shared, path, got.clone()).await;
    Ok(got)
}

async fn remember_icon(shared: &Shared, path: &str, got: (Vec<u8>, String)) {
    let mut cache = shared.icons.lock().await;
    if cache.len() >= ICON_MEMORY {
        cache.clear();
    }
    cache.insert(path.to_string(), got);
}

async fn is_stale(file: &Path) -> bool {
    tokio::fs::metadata(file)
        .await
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|age| age > ICON_STALE)
}

/// Baixa de novo um ícone velho do disco, sem fazer a janela esperar (só com o cliente aberto).
fn refresh_icon(shared: &Shared, path: &str, file: PathBuf) {
    let Some(lcu) = shared.lcu.try_read().ok().and_then(|l| l.clone()) else {
        return;
    };
    let path = path.to_string();
    tokio::spawn(async move {
        if let Ok((bytes, _)) = lcu.get_bytes(&path).await
            && !bytes.is_empty()
        {
            let _ = crate::assets::write_atomic(&file, &bytes);
        }
    });
}

/// Arte do campeão (`http://lcu.localhost/splash/31`): o caminho dela só está no arquivo do campeão,
/// que o cliente tem no disco. A imagem fica na nossa cópia, para a janela sem o cliente aberto.
async fn fetch_splash(shared: &Shared, id: i64) -> Result<(Vec<u8>, String), String> {
    if !(1..=9999).contains(&id) {
        return Err("campeão inválido".into());
    }
    let file = shared
        .data_dir
        .join("icons")
        .join(format!("splash_{id}.jpg"));
    if let Ok(bytes) = tokio::fs::read(&file).await {
        return Ok((bytes, "image/jpeg".into()));
    }
    let lcu = shared.lcu.read().await.clone().ok_or("cliente fechado")?;
    let champ = lcu
        .get(&format!("/lol-game-data/assets/v1/champions/{id}.json"))
        .await
        .map_err(|e| e.to_string())?;
    let path = crate::assets::splash_path(&champ).ok_or("sem arte")?;
    let (bytes, _) = lcu.get_bytes(path).await.map_err(|e| e.to_string())?;
    let _ = crate::assets::write_atomic(&file, &bytes);
    Ok((bytes, "image/jpeg".into()))
}
