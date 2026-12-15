//! Páginas de runas próprias (`rune-pages.json`): salvar, apagar e escolher.

use super::Shared;
use super::import::spawn_apply;
use super::snapshot::update;
use crate::import::{Outcome, Scope};
use crate::own_runes::{self, OwnEntry, OwnPage, OwnPages};
use std::sync::Arc;
use tauri::AppHandle;

/// Campeão do build em tela (as páginas próprias são por campeão).
async fn view_champion(shared: &Shared) -> Option<i64> {
    let s = shared.snapshot.lock().await;
    (s.build.is_some() && s.champion_id > 0).then_some(s.champion_id)
}

/// Grava `next` e só então troca as páginas da memória (se a gravação falhar, memória e arquivo
/// continuam iguais); devolve a lista para a janela.
pub(super) fn store_own(
    shared: &Shared,
    pages: &mut OwnPages,
    next: OwnPages,
) -> Result<Vec<OwnEntry>, String> {
    next.save(&shared.own_runes_path)
        .map_err(|e| crate::t!("own.saveFailed", error = e))?;
    *pages = next;
    Ok(pages.entries())
}

/// Muda uma cópia das páginas com `edit` e, se ela disser que mudou (`Ok(true)`), grava
/// ([`store_own`]). Devolve a lista para a janela e se mudou.
async fn edit_own(
    shared: &Shared,
    edit: impl FnOnce(&mut OwnPages) -> Result<bool, String>,
) -> Result<(Vec<OwnEntry>, bool), String> {
    let mut pages = shared.own_runes.lock().await;
    let mut next = pages.clone();
    if edit(&mut next)? {
        Ok((store_own(shared, &mut pages, next)?, true))
    } else {
        Ok((pages.entries(), false))
    }
}

pub async fn own_pages(shared: &Shared) -> Vec<OwnEntry> {
    shared.own_runes.lock().await.entries()
}

/// Salva a página e a deixa escolhida; se for o campeão em tela, leva para o cliente
/// (quando a janela pode: `apply_change` confere cliente aberto e campeão do jogador).
async fn store_page(
    app: &AppHandle,
    shared: &Arc<Shared>,
    champion_id: i64,
    page_id: Option<u32>,
    page: OwnPage,
    import: bool,
) -> Result<Vec<OwnEntry>, String> {
    let (list, _) = edit_own(shared, |pages| {
        pages.upsert(champion_id, page_id, page);
        Ok(true)
    })
    .await?;
    if import && view_champion(shared).await == Some(champion_id) {
        spawn_apply(app, shared, Scope::RUNES);
    }
    Ok(list)
}

/// Copia a página atual do cliente (só GET) como página sua do campeão: nova (`page_id` vazio,
/// com o nome que ela tem no cliente) ou por cima de uma sua.
pub async fn save_own_runes(
    app: &AppHandle,
    shared: &Arc<Shared>,
    champion_id: i64,
    page_id: Option<u32>,
    name: Option<String>,
) -> Result<Vec<OwnEntry>, String> {
    let lcu = shared
        .lcu()
        .await
        .ok_or_else(|| crate::t!("own.needClient"))?;
    let current = lcu.get("/lol-perks/v1/currentpage").await?;
    let mut page = OwnPage::from_client(&current, own_runes::now_secs())?;
    if let Some(n) = name.as_deref().and_then(own_runes::clean_name) {
        page.name = n;
    }
    if let Some(a) = shared.assets().await {
        page.check(&a)?;
    }
    // A página já está no cliente (é a atual): nada a importar, só o aviso.
    let list = store_page(app, shared, champion_id, page_id, page, false).await?;
    if view_champion(shared).await == Some(champion_id) {
        update(app, shared, |s| {
            s.import.get_or_insert_with(Default::default).runes =
                Some(Outcome::ok(crate::t!("own.savedCurrent")));
        })
        .await;
    }
    Ok(list)
}

/// Página montada na janela (funciona sem o cliente: só grava `rune-pages.json`).
#[allow(clippy::too_many_arguments)]
pub async fn save_own_runes_page(
    app: &AppHandle,
    shared: &Arc<Shared>,
    champion_id: i64,
    page_id: Option<u32>,
    name: String,
    primary_style: i64,
    sub_style: i64,
    perks: Vec<i64>,
) -> Result<Vec<OwnEntry>, String> {
    let mut page = OwnPage::from_editor(primary_style, sub_style, perks, own_runes::now_secs())?;
    page.name = own_runes::clean_name(&name).unwrap_or_default();
    let assets = shared
        .assets()
        .await
        .ok_or_else(|| crate::t!("own.noAssets"))?;
    page.check(&assets)?;
    store_page(app, shared, champion_id, page_id, page, true).await
}

/// Apaga uma página sua; se era a escolhida do campeão em tela, a importação volta ao lolalytics.
pub async fn delete_own_runes(
    app: &AppHandle,
    shared: &Arc<Shared>,
    champion_id: i64,
    page_id: u32,
) -> Result<Vec<OwnEntry>, String> {
    let mut was_active = false;
    let (list, _) = edit_own(shared, |pages| {
        was_active = pages
            .remove(champion_id, page_id)
            .is_some_and(|(_, was)| was);
        Ok(true)
    })
    .await?;
    if was_active && view_champion(shared).await == Some(champion_id) {
        spawn_apply(app, shared, Scope::RUNES);
    }
    Ok(list)
}

/// Escolha de runas na janela.
#[derive(Debug, Clone, Copy, PartialEq)]
enum RuneChoice {
    /// Mais jogada.
    Pick,
    /// Maior WR.
    Win,
    /// Uma página sua.
    Own,
}

impl RuneChoice {
    fn parse(choice: &str) -> Option<Self> {
        match choice {
            "pick" => Some(Self::Pick),
            "win" => Some(Self::Win),
            "own" => Some(Self::Own),
            _ => None,
        }
    }

    /// Como fica em `settings.rune_choice`, a escolha geral (`None`: a página sua vale só para o
    /// campeão dela).
    fn setting(self) -> Option<&'static str> {
        match self {
            Self::Pick => Some("pick"),
            Self::Win => Some("win"),
            Self::Own => None,
        }
    }
}

/// Mais jogada / Maior WR / uma página sua (`page_id`) no campeão em tela. A página sua vale só
/// para esse campeão; Mais jogada e Maior WR também viram a escolha geral (`runeChoice`).
pub async fn choose_runes(
    app: &AppHandle,
    shared: &Arc<Shared>,
    choice: String,
    page_id: Option<u32>,
) -> Result<Vec<OwnEntry>, String> {
    let Some(choice) = RuneChoice::parse(&choice) else {
        return Err(crate::t!("own.unknownChoice", choice = choice));
    };
    let target = page_id.filter(|_| choice == RuneChoice::Own);
    let champion = view_champion(shared).await;
    let (list, mut changed) = edit_own(shared, |pages| {
        if let Some(id) = target
            && !champion.is_some_and(|c| pages.get(c, id).is_some())
        {
            return Err(crate::t!("own.pageGone"));
        }
        Ok(champion.is_some_and(|c| pages.set_active(c, target)))
    })
    .await?;
    if let Some(general) = choice.setting() {
        let mut settings = shared.settings.lock().await;
        if settings.rune_choice != general {
            settings.rune_choice = general.into();
            settings
                .save(&shared.settings_path)
                .map_err(|e| e.to_string())?;
            changed = true;
        }
    }
    if changed {
        spawn_apply(app, shared, Scope::RUNES);
    }
    Ok(list)
}
