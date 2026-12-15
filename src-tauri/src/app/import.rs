//! Levar o build em tela para o cliente (runas, conjunto de itens, feitiços), conforme as
//! configurações e só quando ainda vale.

use super::Shared;
use super::snapshot::{Snapshot, update};
use crate::assets::Assets;
use crate::champselect;
use crate::i18n::Lang;
use crate::import::{itemset, runes, spells};
use crate::lola::model::Build;
use crate::metric::Metric;
use crate::mode::Mode;
use crate::own_runes::{self, Chosen};
use serde::Serialize;
use std::sync::Arc;
use tauri::AppHandle;

#[derive(Debug, Clone, Serialize)]
pub struct Outcome {
    pub ok: bool,
    pub msg: String,
}

impl Outcome {
    pub(super) fn ok(msg: impl Into<String>) -> Self {
        Self {
            ok: true,
            msg: msg.into(),
        }
    }
    pub(super) fn fail(msg: impl Into<String>) -> Self {
        Self {
            ok: false,
            msg: msg.into(),
        }
    }
    pub(super) fn from(r: Result<String, String>) -> Self {
        match r {
            Ok(m) => Self::ok(m),
            Err(e) => Self::fail(e),
        }
    }
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct ImportReport {
    pub runes: Option<Outcome>,
    pub items: Option<Outcome>,
    pub spells: Option<Outcome>,
}

impl ImportReport {
    /// Atualiza só o que esta importação tocou (mudar a runa não apaga o aviso dos itens).
    pub(super) fn merge(&mut self, new: ImportReport) {
        self.runes = new.runes.or(self.runes.take());
        self.items = new.items.or(self.items.take());
        self.spells = new.spells.or(self.spells.take());
    }
}

/// O que uma importação deve escrever no cliente.
#[derive(Debug, Clone, Copy)]
pub struct Scope {
    pub runes: bool,
    pub items: bool,
    pub spells: bool,
}

impl Scope {
    pub const ALL: Self = Self {
        runes: true,
        items: true,
        spells: true,
    };
    pub const RUNES: Self = Self {
        runes: true,
        items: false,
        spells: false,
    };
    pub const ITEMS: Self = Self {
        runes: false,
        items: true,
        spells: false,
    };
}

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
    champselect::may_apply(&phase, in_select, sel.me.as_ref(), champion_id)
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

/// Alias do campeão no cliente (o mesmo do `rawChampionName` da API da partida).
pub(super) async fn champion_alias(shared: &Shared, champion_id: i64) -> Option<String> {
    shared
        .assets
        .read()
        .await
        .as_ref()
        .and_then(|a| a.champion(champion_id).map(|c| c.alias.clone()))
}

/// O build pode ir para o cliente com a sala nesse modo? Senão, a chave da mensagem.
pub(super) fn may_import(room: Option<Mode>, aram_build: bool) -> Result<(), &'static str> {
    match room {
        Some(Mode::Other) => Err("import.unsupportedMode"),
        Some(m) if m.is_aram() != aram_build => Err("import.otherMode"),
        _ => Ok(()),
    }
}

/// Guarda para o overlay a ordem de compra do build importado (lembrete do próximo item).
fn overlay_path(
    shared: &Shared,
    build: &Build,
    champion_id: i64,
    assets: &Assets,
    min: u64,
    choice: Option<&[String]>,
) {
    let alias = assets.champion(champion_id).map(|c| c.alias.clone());
    let (path, alt) = itemset::build_paths(build, assets, build.min_games(min), choice);
    shared.overlay.set_path(alias, path, alt);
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
    let lcu = shared
        .lcu
        .read()
        .await
        .clone()
        .ok_or_else(|| lang.t("err.clientClosed"))?;
    let assets = shared
        .assets
        .read()
        .await
        .clone()
        .ok_or_else(|| lang.t("import.assetsNotLoaded"))?;
    let settings = shared.settings.lock().await.clone();
    // Só importa o build do modo da sala: nada em modos sem dados (Arena, Desordem Raiz…), nem
    // build do Rift no ARAM ou o contrário.
    let room = match lcu.get("/lol-gameflow/v1/session").await {
        Ok(gs) => Mode::from_session(&gs),
        Err(_) => None,
    };
    if let Err(key) = may_import(room, build.aram) {
        return Err(lang.t(key));
    }
    // Overlay: ordem de habilidades do build (próxima habilidade a subir na partida).
    shared.overlay.set_skills(
        assets.champion(champion_id).map(|c| c.alias.clone()),
        build.skill_order.clone().unwrap_or_default(),
    );
    let name = assets
        .champion(champion_id)
        .map(|c| c.name.clone())
        .unwrap_or_default();
    // Nomes que vão para o cliente (página de runas, conjunto de itens) no idioma do app;
    // os prefixos `LC:`/`lc-` não mudam: é por eles que achamos o que é nosso.
    let lane_label = if build.aram {
        lang.t("mode.aram")
    } else {
        champselect::lane_label(lang, &build.lane)
    };
    // Build de confronto: "vs Viego" no nome da página e no título do conjunto.
    let vs_name = build
        .vs
        .as_ref()
        .and_then(|v| assets.champion(v.champion_id))
        .map(|c| c.name.clone());
    let set_label = match &vs_name {
        Some(v) => lang.tf("itemset.vs", &[("lane", &lane_label), ("champion", v)]),
        None => lane_label.clone(),
    };
    // O nome da página é curto (o cliente corta): com confronto, sai a lane.
    let page_label = match &vs_name {
        Some(v) => lang.tf("runes.vs", &[("champion", v)]),
        None => lane_label.clone(),
    };
    let mut rep = ImportReport::default();

    if scope.runes && settings.import_runes {
        // A página escolhida do campeão vale em qualquer lane e confronto.
        let own = shared.own_runes.lock().await.active(champion_id).cloned();
        let body = match own_runes::choose(
            &settings.rune_choice,
            build.runes_pick.as_ref(),
            build.runes_win.as_ref(),
            own.as_ref(),
            build.wr,
            build.min_games(settings.min_games),
        ) {
            Chosen::None => Err(lang.t("import.noRunes")),
            Chosen::Lola(set) => {
                runes::page_body(&runes::page_name(&name, &page_label), set, &assets)
            }
            // A sua página: o nome dela vai no lugar da lane ("LC: Ahri Full AP").
            Chosen::Own(page) => {
                runes::own_page_body(&runes::page_name(&name, &page.name), page, &assets)
            }
        };
        rep.runes = Some(match body {
            Err(e) => Outcome::fail(e),
            Ok(body) => {
                Outcome::from(runes::apply(&lcu, &body, settings.replace_current_page).await)
            }
        });
    }
    if scope.items && settings.import_items {
        let set = itemset::build_item_set(
            &build,
            champion_id,
            &name,
            &set_label,
            &assets,
            build.min_games(settings.min_games),
            lang,
            Metric::from_setting(&settings.metric),
            choice.as_deref(),
        );
        rep.items = Some(Outcome::from(itemset::apply(&lcu, set).await));
        overlay_path(
            shared,
            &build,
            champion_id,
            &assets,
            settings.min_games,
            choice.as_deref(),
        );
    }
    if scope.spells && settings.import_spells {
        let rec: Vec<i64> = build
            .spells
            .first()
            .map(|c| c.ids.iter().filter_map(|s| s.parse().ok()).collect())
            .unwrap_or_default();
        let session = lcu
            .get("/lol-champ-select/v1/session")
            .await
            .ok()
            .as_ref()
            .and_then(champselect::parse);
        rep.spells = match session {
            // Feitiços só existem na seleção, e só valem para o campeão do próprio jogador.
            None => None,
            Some(me) if me.current_champion() != champion_id => None,
            Some(_) if rec.len() != 2 => Some(Outcome::fail(lang.t("import.noSpells"))),
            Some(me) => {
                let pair = spells::arrange(
                    (rec[0], rec[1]),
                    (me.spell1, me.spell2),
                    settings.flash_slot,
                );
                Some(if pair == (me.spell1, me.spell2) {
                    Outcome::ok(lang.t("import.spellsAlready"))
                } else {
                    Outcome::from(spells::apply(&lcu, pair).await)
                })
            }
        };
    }
    Ok(Some(rep))
}
