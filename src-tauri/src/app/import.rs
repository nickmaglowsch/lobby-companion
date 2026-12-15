//! Levar o build em tela para o cliente: quando vale e com o build de qual campeão. O que vai e
//! com que nome são regras de [`crate::import`].

use super::Shared;
use super::snapshot::{Snapshot, update};
use crate::i18n::Lang;
use crate::import::{self, ImportReport, Job, Scope};
use std::sync::Arc;
use tauri::AppHandle;

/// Botão "Importar": manda o build em tela para o cliente, conforme as configurações.
pub async fn reimport(app: &AppHandle, shared: &Shared) -> Result<ImportReport, String> {
    let report = run_import_scoped(shared, Scope::ALL, |_| true)
        .await?
        .ok_or_else(|| crate::t!("import.noBuild"))?;
    update(app, shared, |s| s.import = Some(report.clone())).await;
    Ok(report)
}

/// A janela pode mandar sozinha o que está na tela para o cliente agora?
pub(super) async fn should_auto_apply(shared: &Shared, champion_id: i64) -> bool {
    // Sem o cliente (só a janela aberta, com a cópia dos dados): nada a importar.
    if !shared.settings.lock().await.auto_import || shared.lcu.read().await.is_none() {
        return false;
    }
    let (phase, in_select) = {
        let s = shared.snapshot.lock().await;
        (s.phase.clone(), s.in_champ_select)
    };
    let sel = shared.select.lock().await;
    import::may_apply(&phase, in_select, sel.me.as_ref(), champion_id)
}

/// Algo mudou na janela (runa, amostra mínima): leva a mudança para o cliente.
pub async fn apply_change(app: &AppHandle, shared: &Arc<Shared>, scope: Scope) {
    // Carregando: a busca em andamento importa (ou não) com as configurações novas.
    let viewed = {
        let s = shared.snapshot.lock().await;
        (s.build.is_some() && !s.loading).then_some(s.champion_id)
    };
    let Some(champion_id) = viewed else {
        return;
    };
    if !should_auto_apply(shared, champion_id).await {
        return;
    }
    // Importa só se a tela ainda mostra o campeão conferido acima (o de outro não vai).
    match run_import_scoped(shared, scope, |s| s.champion_id == champion_id).await {
        Ok(None) => {}
        Ok(Some(r)) => {
            update(app, shared, |s| {
                s.import.get_or_insert_with(Default::default).merge(r)
            })
            .await
        }
        Err(e) => update(app, shared, |s| s.warning = Some(e)).await,
    }
}

/// [`apply_change`] em segundo plano (quem chama não espera o cliente).
pub(super) fn spawn_apply(app: &AppHandle, shared: &Arc<Shared>, scope: Scope) {
    let (app, shared) = (app.clone(), shared.clone());
    tauri::async_runtime::spawn(async move { apply_change(&app, &shared, scope).await });
}

/// Importa o build em tela. `still` confere, com o snapshot travado e já na vez desta importação,
/// se ela ainda vale; senão (ou com o build ainda carregando) devolve `Ok(None)` sem mexer em nada.
/// O build e o campeão são lidos juntos: nunca vai o build de um com o nome de outro.
pub(super) async fn run_import_scoped(
    shared: &Shared,
    scope: Scope,
    still: impl FnOnce(&Snapshot) -> bool,
) -> Result<Option<ImportReport>, String> {
    let _one_at_a_time = shared.import_lock.lock().await;
    let lang = Lang::current();
    let (build, champion_id, choice) = {
        let s = shared.snapshot.lock().await;
        if s.loading || !still(&s) {
            return Ok(None);
        }
        (
            s.build.clone().ok_or_else(|| lang.t("import.noBuild"))?,
            s.champion_id,
            s.core_choice.clone(),
        )
    };
    let lcu = shared.client().await?;
    let assets = shared
        .assets()
        .await
        .ok_or_else(|| lang.t("import.assetsNotLoaded"))?;
    let settings = shared.settings.lock().await.clone();
    let own_page = shared.own_runes.lock().await.active(champion_id).cloned();
    let job = Job {
        build: &build,
        champion_id,
        core_choice: choice.as_deref(),
        assets: &assets,
        settings: &settings,
        own_page: own_page.as_ref(),
    };
    let (report, overlay) = import::run(&lcu, &job, scope, lang).await?;
    // Overlay: ordem de habilidades (próxima a subir) e, com o conjunto importado, a ordem de
    // compra (lembrete do próximo item).
    shared
        .overlay
        .set_skills(overlay.alias.clone(), overlay.skills);
    if let Some((path, alt)) = overlay.buy {
        shared.overlay.set_path(overlay.alias, path, alt);
    }
    Ok(Some(report))
}
