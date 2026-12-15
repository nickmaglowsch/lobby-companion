//! Sugestão de bans: pelos campeões do seu time ou, sem ninguém declarado, pela tier list da lane.

use super::Shared;
use super::build::{fetch, fetch_build, query};
use super::snapshot::{BanAdvice, next_gen, update_if};
use crate::assets::lolalytics_slug;
use crate::bans;
use crate::champselect::Ally;
use crate::lola::Ep;
use crate::lola::extra;
use crate::lola::model::Build;
use crate::metric::Metric;
use crate::picks;
use crate::settings::Settings;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use tauri::AppHandle;

fn declare_note() -> String {
    crate::t!("bans.declareMine")
}

/// Recalcula a sugestão de bans: na seleção, pelos campeões do seu time (escolhidos ou
/// declarados); fora dela, pelo campeão em tela. Um build geral por campeão (cache de 6 h).
pub async fn refresh_bans(app: &AppHandle, shared: &Arc<Shared>) {
    let current = &shared.bans_gen;
    let generation = next_gen(current);
    let settings = shared.settings.lock().await.clone();
    // No ARAM não há bans.
    if !settings.suggest_bans || shared.snapshot.lock().await.mode.is_aram() {
        update_if(app, shared, current, generation, |s| s.bans = None).await;
        return;
    }
    let (in_select, champion_id, lane) = {
        let s = shared.snapshot.lock().await;
        (s.in_champ_select, s.champion_id, s.lane.clone())
    };
    let (allies, unavailable, my_lane) = {
        let sel = shared.select.lock().await;
        let (allies, unavailable) = match &sel.draft {
            Some(d) if in_select => (d.allies.clone(), d.ban_excluded()),
            _ if !in_select && champion_id > 0 => (
                vec![Ally {
                    champion_id,
                    lane,
                    me: true,
                }],
                vec![champion_id],
            ),
            _ => (Vec::new(), Vec::new()),
        };
        (allies, unavailable, sel.my_lane.clone())
    };
    if let Some(lane) = my_lane.filter(|_| in_select && allies.is_empty()) {
        bans_by_tier(app, shared, generation, &settings, lane, &unavailable).await;
        return;
    }
    if allies.is_empty() {
        update_if(app, shared, current, generation, |s| {
            s.bans = in_select.then(|| BanAdvice {
                note: Some(crate::t!("bans.declareAny")),
                ..Default::default()
            })
        })
        .await;
        return;
    }
    update_if(app, shared, current, generation, |s| {
        // Os da tier list não valem para a conta pelo time.
        let (picks, lane_picks, lane_for, metric) = s
            .bans
            .take()
            .filter(|b| !b.by_tier)
            .map(|b| (b.picks, b.lane_picks, b.lane_for, b.metric))
            .unwrap_or_default();
        s.bans = Some(BanAdvice {
            loading: true,
            based_on: allies.clone(),
            picks,
            lane_picks,
            lane_for,
            metric,
            ..Default::default()
        });
    })
    .await;
    let assets = shared.assets.read().await.clone();
    let mut builds: Vec<(Ally, Build)> = Vec::new();
    let mut missing: Vec<String> = Vec::new();
    for ally in allies.iter().take(5) {
        let Some(c) = assets.as_ref().and_then(|a| a.champion(ally.champion_id)) else {
            continue;
        };
        let q = query(
            &settings,
            Ep::BuildFull,
            lolalytics_slug(&c.alias),
            ally.lane.clone(),
            None,
        );
        match fetch_build(shared, &q).await {
            Ok((b, _)) if !b.matchups.is_empty() => builds.push((ally.clone(), b)),
            _ => missing.push(c.name.clone()),
        }
        if current.load(Ordering::SeqCst) != generation {
            return; // o time mudou enquanto buscava; a conta nova assume
        }
    }
    let inputs: Vec<(Ally, &Build)> = builds.iter().map(|(a, b)| (a.clone(), b)).collect();
    let metric = Metric::from_setting(&settings.metric);
    let picks = bans::suggest(&inputs, &unavailable, 5, metric);
    // Lista individual: só o seu campeão, oponentes da sua lane, sem repetir a do time.
    let in_team: Vec<i64> = picks.iter().map(|p| p.champion_id).collect();
    let mine = builds.iter().find(|(a, _)| a.me);
    let lane_picks = mine
        .map(|(me, b)| bans::lane_suggest(me, b, &unavailable, &in_team, 5, metric))
        .unwrap_or_default();
    let lane_for = mine.map(|(me, b)| Ally {
        lane: Some(b.lane.clone())
            .filter(|l| !l.is_empty())
            .or(me.lane.clone()),
        ..me.clone()
    });
    let lane_note = if mine.is_none() {
        Some(declare_note())
    } else if lane_picks.is_empty() {
        Some(crate::t!("bans.noLaneOpponent"))
    } else {
        None
    };
    let note = (!missing.is_empty()).then(|| crate::t!("bans.noData", names = missing.join(", ")));
    update_if(app, shared, current, generation, |s| {
        s.bans = Some(BanAdvice {
            loading: false,
            based_on: allies,
            picks,
            note,
            lane_picks,
            lane_for,
            lane_note,
            metric,
            ..Default::default()
        })
    })
    .await;
}

/// Ninguém do seu time declarou ainda: bans pela força geral na sua lane (uma tier list, com cache).
/// A sua lane e não todas: o oponente direto é quem mais pesa no seu jogo, e a mesma tier list
/// já serve para a sugestão de pick (sem requisição a mais).
async fn bans_by_tier(
    app: &AppHandle,
    shared: &Arc<Shared>,
    generation: u64,
    settings: &Settings,
    lane: String,
    unavailable: &[i64],
) {
    let current = &shared.bans_gen;
    update_if(app, shared, current, generation, |s| {
        let (picks, metric) = s
            .bans
            .take()
            .filter(|b| b.by_tier)
            .map(|b| (b.picks, b.metric))
            .unwrap_or_default();
        s.bans = Some(BanAdvice {
            loading: true,
            picks,
            metric,
            by_tier: true,
            lane: Some(lane.clone()),
            ..Default::default()
        });
    })
    .await;
    let q = query(settings, Ep::List, String::new(), Some(lane.clone()), None);
    let metric = Metric::from_setting(&settings.metric);
    let result = fetch(shared, &q, extra::parse_list).await;
    let advice = match result {
        // Ninguém declarou, nem você: a lista individual espera o seu campeão.
        Ok(list) => BanAdvice {
            picks: picks::tier_bans(&list, unavailable, 5, metric),
            metric,
            by_tier: true,
            lane: Some(lane),
            page_url: Some(q.page_url()),
            lane_note: Some(declare_note()),
            ..Default::default()
        },
        Err(e) => BanAdvice {
            note: Some(crate::t!("tierList.unavailable", error = e)),
            by_tier: true,
            lane: Some(lane),
            lane_note: Some(declare_note()),
            ..Default::default()
        },
    };
    update_if(app, shared, current, generation, |s| s.bans = Some(advice)).await;
}
