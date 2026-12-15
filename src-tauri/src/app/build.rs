//! Build em tela: busca no lolalytics (geral ou contra um campeão), escolha do núcleo e do modo.

use super::Shared;
use super::aram::refresh_cards;
use super::ban_advice::refresh_bans;
use super::import::{Scope, apply_change, champion_alias, run_import_scoped, should_auto_apply};
use super::pick_advice::refresh_picks;
use super::snapshot::{Snapshot, next_gen, update, update_if};
use crate::assets::lolalytics_slug;
use crate::champselect;
use crate::i18n::Lang;
use crate::import::itemset;
use crate::lola::model::{self, Build};
use crate::lola::{Ep, Query};
use crate::mode::Mode;
use crate::settings::Settings;
use serde_json::Value;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use tauri::AppHandle;

/// Busca o build no lolalytics, mostra e (se pedido) importa.
pub async fn load_build(
    app: &AppHandle,
    shared: &Arc<Shared>,
    champion_id: i64,
    lane: Option<String>,
    do_import: bool,
    generation: u64,
) {
    let current = &shared.build_gen;
    // O confronto vem do snapshot, lido junto com o início da busca.
    let Some((vs, mode, cards_gen)) = update_if(app, shared, current, generation, |s| {
        // No ARAM não há lane nem confronto.
        let lane = lane.clone().filter(|_| !s.mode.is_aram());
        if s.mode.is_aram() {
            s.vs_champion_id = 0;
            s.vs_lane = None;
        }
        // O build de outro campeão (ou de outro modo) não fica na tela com o nome deste.
        let stale = |b: &Arc<Build>| b.aram != s.mode.is_aram();
        if s.champion_id != champion_id || s.build.as_ref().is_some_and(stale) {
            s.build = None;
        }
        if s.champion_id != champion_id {
            s.core_choice = None;
        }
        s.champion_id = champion_id;
        s.lane.clone_from(&lane);
        s.loading = true;
        s.error = None;
        s.warning = None;
        s.import = None;
        let vs = (s.vs_champion_id > 0).then(|| (s.vs_champion_id, s.vs_lane.clone()));
        // Com o snapshot travado: as cartas seguem a mesma ordem dos builds.
        (vs, s.mode, next_gen(&shared.cards_gen))
    })
    .await
    else {
        return; // outra busca já começou
    };
    let assets = shared.assets.read().await.clone();
    let Some(champ) = assets.as_ref().and_then(|a| a.champion(champion_id)) else {
        update_if(app, shared, current, generation, |s| {
            s.loading = false;
            // Sem o build antigo (de outro campeão) na tela, "Importar" não o manda com este nome.
            s.build = None;
            s.error = Some(crate::t!("err.unknownChampion"));
        })
        .await;
        return;
    };
    // Cartas do Desordem em paralelo: vêm de outro site e não esperam o build.
    let cards_champ = champ.clone();
    {
        let (app, shared, champ) = (app.clone(), shared.clone(), champ.clone());
        tauri::async_runtime::spawn(async move {
            refresh_cards(&app, &shared, mode, champ, cards_gen, None).await
        });
    }
    let settings = shared.settings.lock().await.clone();
    let vs_champ = vs.and_then(|(id, l)| {
        let c = assets.as_ref()?.champion(id)?;
        Some((lolalytics_slug(&c.alias), &c.name, l))
    });
    let mut q = query(
        &settings,
        Ep::BuildFull,
        lolalytics_slug(&champ.alias),
        lane,
        None,
    );
    if mode.is_aram() {
        q = q.into_aram();
    }
    let result = match vs_champ {
        Some((slug, vs_name, vs_lane)) if slug != q.slug => {
            let vq = Query {
                // Sem lane escolhida: o oponente na mesma lane que você.
                vs_lane: vs_lane.or_else(|| q.lane.clone()),
                vs: Some(slug),
                ..q.clone()
            };
            match fetch_build(shared, &vq).await {
                Ok((b, w)) if b.n > 0 => {
                    // O confronto não traz núcleos: as builds da escolha vêm do geral (o mesmo
                    // pedido dos bans, no cache de 6 h). Sem ele, só o confronto.
                    let b = match fetch_build(shared, &q).await {
                        Ok((mut g, _)) => {
                            if let Some(a) = assets.as_ref() {
                                g.fit_cores(a);
                            }
                            b.with_general(&g)
                        }
                        Err(_) => b,
                    };
                    q = vq;
                    Ok((b, w))
                }
                _ => {
                    let lane = vq
                        .vs_lane
                        .as_deref()
                        .map(|l| champselect::lane_label(Lang::current(), l))
                        .filter(|l| !l.is_empty());
                    let msg = match lane {
                        Some(lane) => crate::t!(
                            "warn.noVsGamesLane",
                            champion = champ.name,
                            vs = vs_name,
                            lane = lane
                        ),
                        None => crate::t!("warn.noVsGames", champion = champ.name, vs = vs_name),
                    };
                    fetch_build(shared, &q).await.map(|(b, w)| {
                        let warn = match w {
                            Some(w) => format!("{msg}. {w}"),
                            None => msg,
                        };
                        (b, Some(warn))
                    })
                }
            }
        }
        _ => fetch_build(shared, &q).await,
    };
    let ok = result.is_ok();
    let shown = match result {
        Err(e) => {
            update_if(app, shared, current, generation, |s| {
                s.loading = false;
                s.build = None;
                s.error = Some(e);
            })
            .await
        }
        Ok((mut build, warning)) => {
            build.slug.clone_from(&q.slug);
            if let Some(a) = assets.as_ref() {
                build.fit_cores(a);
            }
            if !build.lane.is_empty() {
                q.lane = Some(build.lane.clone());
            }
            let url = q.page_url();
            update_if(app, shared, current, generation, |s| {
                s.loading = false;
                s.lane = q.lane;
                s.page_url = Some(url);
                s.warning = warning;
                s.build = Some(Arc::new(build));
            })
            .await
        }
    };
    if shown.is_none() {
        return; // trocou de campeão enquanto buscava
    }
    // Com o build na mão, as cartas passam a ser as dele.
    if ok && mode == Mode::Mayhem {
        let (app, shared) = (app.clone(), shared.clone());
        tauri::async_runtime::spawn(async move {
            let path = shown_path(&shared, champion_id).await;
            refresh_cards(&app, &shared, mode, cards_champ, cards_gen, Some(&path)).await
        });
    }
    if ok && do_import {
        // Só o build desta busca: se outra começou enquanto esperava a vez, ela decide o dela.
        let still = |_: &Snapshot| current.load(Ordering::SeqCst) == generation;
        match run_import_scoped(shared, Scope::ALL, still).await {
            Ok(None) => {}
            Ok(Some(r)) => {
                update_if(app, shared, current, generation, |s| s.import = Some(r)).await;
            }
            Err(e) => {
                update_if(app, shared, current, generation, |s| s.warning = Some(e)).await;
            }
        }
    }
    // Fora da seleção, os bans são os do campeão em tela; na seleção, vêm do time (`handle_session`).
    if ok && !shared.snapshot.lock().await.in_champ_select {
        refresh_bans(app, shared).await;
    }
}

pub(super) async fn fetch_build(
    shared: &Shared,
    q: &Query,
) -> Result<(Build, Option<String>), String> {
    shared
        .lola
        .get(q)
        .await
        .and_then(|f| model::parse_build_full(&f.data).map(|b| (b, f.stale_warning)))
}

/// Consulta ao lolalytics com os filtros das configurações (elo, região, patch).
pub(super) fn query(
    settings: &Settings,
    ep: Ep,
    slug: String,
    lane: Option<String>,
    vs_lane: Option<String>,
) -> Query {
    Query {
        ep,
        slug,
        lane,
        vs_lane,
        tier: settings.tier.clone(),
        region: settings.region.clone(),
        patch: settings.patch_opt(),
        ..Default::default()
    }
}

/// `list`/`counter`/`build-team` (cache de 6 h) já lidos pelo parser do endpoint.
pub(super) async fn fetch<T>(
    shared: &Shared,
    q: &Query,
    parse: impl FnOnce(&Value) -> Result<T, String>,
) -> Result<T, String> {
    shared.lola.get(q).await.and_then(|f| parse(&f.data))
}

/// Ordem de compra do build em tela (com o núcleo escolhido), para as cartas.
pub(super) async fn shown_path(shared: &Shared, champion_id: i64) -> Vec<i64> {
    let (build, choice) = {
        let s = shared.snapshot.lock().await;
        (
            s.build.clone().filter(|_| s.champion_id == champion_id),
            s.core_choice.clone(),
        )
    };
    let min = shared.settings.lock().await.min_games;
    match (build, shared.assets.read().await.as_ref()) {
        (Some(b), Some(a)) => {
            let min = b.min_games(min);
            let plan = itemset::Plan::new(&b, a, min, choice.as_deref());
            itemset::build_path(&b, a, min, &plan)
        }
        _ => Vec::new(),
    }
}

/// Núcleo escolhido na janela (`None` = o mais jogado): o conjunto de itens (se a importação
/// automática vale agora), o lembrete do overlay e as cartas passam a seguir essa build.
pub async fn set_core(app: &AppHandle, shared: &Arc<Shared>, ids: Option<Vec<String>>) {
    let (mode, champion_id, in_game) = update(app, shared, |s| {
        s.core_choice = ids;
        let in_game = ["GameStart", "InProgress", "Reconnect"].contains(&s.phase.as_str());
        (s.mode, s.champion_id, in_game)
    })
    .await;
    apply_change(app, shared, Scope::ITEMS).await;
    // Na partida não há importação: o lembrete do próximo item passa direto para a escolhida
    // (só se o campeão em tela é o da partida).
    if in_game && let Some(alias) = champion_alias(shared, champion_id).await {
        let path = shown_path(shared, champion_id).await;
        shared.overlay.choose_path(&alias, path);
    }
    if mode == Mode::Mayhem {
        let champ = shared
            .assets
            .read()
            .await
            .as_ref()
            .and_then(|a| a.champion(champion_id).cloned());
        if let Some(champ) = champ {
            let generation = next_gen(&shared.cards_gen);
            let path = shown_path(shared, champion_id).await;
            refresh_cards(app, shared, mode, champ, generation, Some(&path)).await;
        }
    }
}

/// Modo escolhido na janela (a sala volta a mandar quando o cliente muda de fase). Recarrega o
/// campeão em tela com os dados do modo.
pub async fn set_mode(app: &AppHandle, shared: &Arc<Shared>, mode: Mode) {
    let champion_id = update(app, shared, |s| {
        s.mode = mode;
        s.vs_champion_id = 0;
        s.vs_lane = None;
        s.champion_id
    })
    .await;
    if champion_id > 0 {
        lookup(app, shared, champion_id, None).await;
    }
    refresh_bans(app, shared).await;
    refresh_picks(app, shared).await;
}

/// Escolhe (ou limpa) o campeão do outro lado e recarrega o build em tela.
pub async fn set_vs(
    app: &AppHandle,
    shared: &Arc<Shared>,
    vs_champion_id: Option<i64>,
    vs_lane: Option<String>,
) {
    let vs = vs_champion_id.filter(|id| *id > 0);
    // O confronto mora só no snapshot (a busca lê de lá): escolher e ler o campeão em tela
    // acontecem juntos, sem uma cópia à parte que pudesse ficar fora de ordem.
    let (champion_id, lane) = update(app, shared, |s| {
        s.vs_champion_id = vs.unwrap_or(0);
        s.vs_lane = vs.and(vs_lane);
        (s.champion_id, s.lane.clone())
    })
    .await;
    if champion_id > 0 {
        lookup(app, shared, champion_id, lane).await;
    }
}

/// Troca de campeão, lane ou filtro na janela: carrega e, quando pode, já leva para o cliente.
pub async fn lookup(app: &AppHandle, shared: &Arc<Shared>, champion_id: i64, lane: Option<String>) {
    // A última escolhida vence: as buscas anteriores param de escrever e de importar.
    let generation = next_gen(&shared.build_gen);
    let apply = should_auto_apply(shared, champion_id).await;
    load_build(app, shared, champion_id, lane, apply, generation).await;
}

/// Clique na tier list: o build do campeão no modo dela. Na seleção quem manda no modo é a sala.
pub async fn open_build(
    app: &AppHandle,
    shared: &Arc<Shared>,
    champion_id: i64,
    lane: Option<String>,
    aram: bool,
) {
    update(app, shared, |s| {
        if !s.in_champ_select && s.mode.is_aram() != aram {
            s.mode = if aram { Mode::Aram } else { Mode::Rift };
            s.vs_champion_id = 0;
            s.vs_lane = None;
        }
    })
    .await;
    lookup(app, shared, champion_id, lane).await;
}
