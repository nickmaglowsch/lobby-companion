//! Sugestão de pick para a sua posição, sinergia com os aliados e plano de jogo da composição.

use super::Shared;
use super::aram::{bench_wanted, refresh_bench};
use super::build::{fetch, query};
use super::snapshot::{PickAdvice, SynergyAdvice, next_gen, update_if};
use crate::assets::lolalytics_slug;
use crate::champselect::{Ally, Draft};
use crate::lola::Ep;
use crate::lola::extra::{self, Counters, Team};
use crate::metric::Metric;
use crate::picks::{self, PickSuggestion};
use crate::plan;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use tauri::AppHandle;

/// Maestria do jogador local (só GET; uma vez por seleção).
async fn mastery(shared: &Shared) -> Result<Vec<(i64, u64)>, String> {
    if let Some(m) = shared.select.lock().await.mastery.clone() {
        return Ok(m);
    }
    let lcu = shared.client().await?;
    let v = lcu
        .get("/lol-champion-mastery/v1/local-player/champion-mastery")
        .await
        .map_err(|e| e.to_string())?;
    let m = extra::parse_mastery(&v);
    shared.select.lock().await.mastery = Some(m.clone());
    Ok(m)
}

/// Recalcula a sugestão de pick e a sinergia quando a seleção muda. Requisições ao lolalytics
/// (cache de 6 h): a tier list da sua lane, o `build-team` do seu campeão (sinergia), um
/// `counter` por inimigo visível (até 5) e um `build-team` por aliado com lane (até 4).
pub async fn refresh_picks(app: &AppHandle, shared: &Arc<Shared>) {
    let current = &shared.picks_gen;
    let generation = next_gen(current);
    // Para de buscar assim que uma conta mais nova começa (as escritas também conferem).
    let stale = || current.load(Ordering::SeqCst) != generation;
    let settings = shared.settings.lock().await.clone();
    let (in_select, mode) = {
        let s = shared.snapshot.lock().await;
        (s.in_champ_select, s.mode)
    };
    if !settings.suggest_picks || !in_select || mode.is_aram() {
        let bench = bench_wanted(in_select, mode);
        update_if(app, shared, current, generation, |s| {
            s.picks = None;
            s.synergy = None;
            if !bench {
                s.bench = None;
            }
        })
        .await;
        if bench {
            refresh_bench(app, shared, &settings, mode, generation).await;
        }
        return;
    }
    update_if(app, shared, current, generation, |s| s.bench = None).await;
    let (lane, draft) = {
        let sel = shared.select.lock().await;
        (sel.my_lane.clone(), sel.draft.clone().unwrap_or_default())
    };
    let Some(lane) = lane else {
        update_if(app, shared, current, generation, |s| {
            s.picks = Some(PickAdvice {
                note: Some(crate::t!("picks.noPosition")),
                ..Default::default()
            });
            s.synergy = None;
        })
        .await;
        return;
    };
    let mates: Vec<Ally> = draft
        .allies
        .iter()
        .filter(|a| !a.me && a.lane.is_some())
        .take(4)
        .cloned()
        .collect();
    let enemies: Vec<i64> = draft.enemies.iter().take(5).copied().collect();
    update_if(app, shared, current, generation, |s| {
        let (prev, metric, blind) = s
            .picks
            .take()
            .map(|p| (p.suggestions, p.metric, p.blind))
            .unwrap_or_default();
        s.picks = Some(PickAdvice {
            loading: true,
            lane: Some(lane.clone()),
            pool: settings.pick_pool.clone(),
            suggestions: prev,
            metric,
            blind,
            enemies: enemies.clone(),
            allies: mates.clone(),
            ..Default::default()
        });
    })
    .await;
    let assets = shared.assets.read().await.clone();
    let slug = |id: i64| {
        assets
            .as_ref()
            .and_then(|a| a.champion(id))
            .map(|c| (lolalytics_slug(&c.alias), c.name.clone()))
    };
    let list_q = query(&settings, Ep::List, String::new(), Some(lane.clone()), None);
    let list = match fetch(shared, &list_q, extra::parse_list).await {
        Ok(l) => l,
        Err(e) => {
            update_if(app, shared, current, generation, |s| {
                if let Some(p) = s.picks.as_mut() {
                    p.loading = false;
                    p.note = Some(crate::t!("tierList.unavailable", error = e));
                }
            })
            .await;
            return;
        }
    };
    if stale() {
        return;
    }

    // Sinergia do seu campeão (escolhido ou declarado) com os aliados declarados.
    let me = draft.allies.iter().find(|a| a.me).cloned();
    let synergy = match me
        .as_ref()
        .and_then(|m| Some((m.champion_id, slug(m.champion_id)?)))
    {
        Some((id, (my_slug, _))) if !mates.is_empty() => {
            let q = query(&settings, Ep::BuildTeam, my_slug, Some(lane.clone()), None);
            let team = fetch(shared, &q, extra::parse_build_team).await;
            team.ok().map(|team| SynergyAdvice {
                champion_id: id,
                lane: lane.clone(),
                base_wr: list.get(id).map(|e| e.wr),
                lines: picks::synergy_lines(&team, &mates),
                page_url: Some(q.page_url()),
            })
        }
        _ => None,
    };
    if update_if(app, shared, current, generation, |s| s.synergy = synergy)
        .await
        .is_none()
    {
        return;
    }

    // Candidatos: o seu pool (maestria) ou a tier list da lane. O seu próprio campeão continua
    // valendo (dá para ver como ele se compara), menos se foi banido ou pego por outro; o resto do
    // que está indisponível sai.
    let exclude = draft.taken.clone();
    let mut notes: Vec<String> = Vec::new();
    let mut pool_kind = settings.pick_pool.clone();
    let mut owned: Vec<(i64, u64)> = Vec::new();
    let mut candidates = Vec::new();
    if pool_kind == "mastery" {
        match mastery(shared).await {
            Ok(m) => {
                candidates = picks::pool_from_mastery(&m, &list, &exclude, picks::POOL_SIZE);
                owned = m;
            }
            Err(e) => notes.push(crate::t!("picks.masteryUnavailable", error = e)),
        }
        if candidates.is_empty() {
            notes.push(crate::t!("picks.poolEmpty"));
            pool_kind = "tier".into();
        }
    }
    if pool_kind != "mastery" {
        candidates = picks::pool_from_tier(&list, &exclude, picks::POOL_SIZE);
    }

    let mut counters: Vec<(i64, String, Counters)> = Vec::new();
    for &e in &enemies {
        let Some((e_slug, name)) = slug(e) else {
            continue;
        };
        let e_lane = picks::enemy_lane(&list, e, &lane);
        let q = query(
            &settings,
            Ep::Counter,
            e_slug,
            Some(e_lane.clone()),
            Some(lane.clone()),
        );
        match fetch(shared, &q, extra::parse_counter).await {
            Ok(c) => counters.push((e, e_lane, c)),
            Err(_) => notes.push(crate::t!("picks.noCounter", name = name)),
        }
        if stale() {
            return;
        }
    }
    let mut teams: Vec<(i64, String, Team)> = Vec::new();
    for a in &mates {
        let (Some((a_slug, name)), Some(a_lane)) = (slug(a.champion_id), a.lane.clone()) else {
            continue;
        };
        let q = query(&settings, Ep::BuildTeam, a_slug, Some(a_lane.clone()), None);
        match fetch(shared, &q, extra::parse_build_team).await {
            Ok(t) => teams.push((a.champion_id, a_lane, t)),
            Err(_) => notes.push(crate::t!("picks.noSynergy", name = name)),
        }
        if stale() {
            return;
        }
    }
    let enemy_inputs: Vec<picks::Enemy> = counters
        .iter()
        .map(|(id, l, c)| picks::Enemy {
            champion_id: *id,
            lane: l.clone(),
            counters: c,
        })
        .collect();
    let mate_inputs: Vec<picks::Mate> = teams
        .iter()
        .map(|(id, l, t)| picks::Mate {
            champion_id: *id,
            lane: l.clone(),
            team: t,
        })
        .collect();
    let metric = Metric::from_setting(&settings.metric);
    let mut suggestions = picks::suggest(
        &lane,
        &list,
        &candidates,
        &enemy_inputs,
        &mate_inputs,
        &owned,
        picks::TOP,
        metric,
    );
    tag_damage_mix(shared, &draft, &mut suggestions).await;
    let blind = picks::blind(&list, &enemies, &lane);
    update_if(app, shared, current, generation, |s| {
        s.picks = Some(PickAdvice {
            loading: false,
            lane: Some(lane),
            pool: pool_kind,
            suggestions,
            metric,
            enemies,
            allies: mates,
            blind,
            note: (!notes.is_empty()).then(|| notes.join("; ")),
            page_url: Some(list_q.page_url()),
        })
    })
    .await;
}

/// Rótulo "traz dano mágico/físico" nas sugestões mostradas (`picks::tag_damage`). O tipo de dano
/// dos aliados (escolhidos ou declarados, sem você) e só das sugestões mostradas vem do cliente
/// (GET local, cache em memória em `composition.rs`); nada no lolalytics. Com menos de 3 aliados,
/// nem pergunta.
async fn tag_damage_mix(
    shared: &Shared,
    draft: &Draft,
    suggestions: &mut [PickSuggestion],
) {
    let allies: Vec<i64> = draft
        .allies
        .iter()
        .filter(|a| !a.me)
        .map(|a| a.champion_id)
        .collect();
    if allies.len() < 3 || suggestions.is_empty() {
        return;
    }
    let lcu = shared.lcu.read().await.clone();
    let ids: Vec<i64> = allies
        .iter()
        .copied()
        .chain(suggestions.iter().map(|s| s.champion_id))
        .collect();
    let types = crate::composition::damage_types(lcu.as_ref(), &ids).await;
    picks::tag_damage(suggestions, &allies, &types);
}

/// A sua posição atribuída na seleção (lane do lolalytics, `LANES`); `None` = o cliente não deu.
pub async fn my_lane(shared: &Shared) -> Option<String> {
    shared.select.lock().await.my_lane.clone()
}

/// Plano de jogo da composição (`plan.rs`): o WR por duração de cada campeão da seleção (aliados
/// escolhidos ou declarados, com a lane deles; inimigos visíveis, na lane mais jogada). Um
/// `build-full` por campeão, o mesmo dos bans, com o cache de 6 h e 1 requisição por segundo. `None`
/// com a opção desligada, fora da seleção ou no ARAM.
pub async fn game_plan(shared: &Shared) -> Option<plan::GamePlan> {
    let settings = shared.settings.lock().await.clone();
    let (in_select, mode) = {
        let s = shared.snapshot.lock().await;
        (s.in_champ_select, s.mode)
    };
    if !plan::allowed(settings.game_plan, in_select, mode) {
        return None;
    }
    let draft = shared.select.lock().await.draft.clone()?;
    // O draft mudou no meio da conta (a janela já pediu outra): para de buscar os que sobraram.
    let stale = async || shared.select.lock().await.draft.as_ref() != Some(&draft);
    let assets = shared.assets.read().await.clone();
    let alias = |id: i64| Some(lolalytics_slug(&assets.as_ref()?.champion(id)?.alias));
    let get = async |id: i64, lane: Option<String>| -> (i64, Option<plan::Phases>) {
        let Some(slug) = alias(id) else {
            return (id, None);
        };
        let q = query(&settings, Ep::BuildFull, slug, lane, None);
        (
            id,
            fetch(shared, &q, |v| Ok(plan::phases(v)))
                .await
                .ok()
                .flatten(),
        )
    };
    let mut allies = Vec::new();
    for a in draft.allies.iter().take(5) {
        if stale().await {
            return None;
        }
        allies.push(get(a.champion_id, a.lane.clone()).await);
    }
    let mut enemies = Vec::new();
    for &e in draft.enemies.iter().take(5) {
        if stale().await {
            return None;
        }
        enemies.push(get(e, None).await);
    }
    Some(plan::plan(&allies, &enemies, assets.as_deref()))
}
