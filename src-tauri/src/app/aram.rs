//! ARAM e ARAM: Desordem: o banco (o seu campeão e os do banco) e as cartas do campeão em tela.

use super::Shared;
use super::build::{fetch, query, shown_path};
use super::snapshot::{BenchAdvice, BenchOption, CardAdvice, next_gen, update, update_if};
use crate::champselect::{self, Me};
use crate::fit::{Profile, Style};
use crate::i18n::Lang;
use crate::lola::Ep;
use crate::lola::extra;
use crate::mayhem::Cards;
use crate::mode::Mode;
use crate::settings::Settings;
use std::sync::Arc;
use tauri::AppHandle;

/// O banco do ARAM aparece? Só na seleção de um modo ARAM; não depende de "Sugerir picks" (essa opção
/// fala dos picks da sua posição, que o ARAM não tem).
pub(super) fn bench_wanted(in_select: bool, mode: Mode) -> bool {
    in_select && mode.is_aram()
}

/// Ordem do banco: com WR (ARAM), do maior para o menor; sem WR (Desordem), quem tem combo forte,
/// depois quem tem combos. Empate: a ordem do cliente.
pub(super) fn sort_bench(options: &mut [BenchOption]) {
    options.sort_by(|a, b| {
        b.wr.unwrap_or(0.0)
            .total_cmp(&a.wr.unwrap_or(0.0))
            .then(b.strong.cmp(&a.strong))
            .then(b.combos.cmp(&a.combos))
    });
}

/// ARAM: o seu campeão e os do banco, para comparar. Antes de você escolher, as cartas de campeão
/// que o cliente ofereceu (só GET). ARAM: WR da tier list do ARAM (uma requisição, cache de 6 h).
/// Desordem: combos de cartas de cada um (a base aberta não tem WR, e o do ARAM enganaria).
/// Nunca troca de campeão: clicar só mostra o build.
pub(super) async fn refresh_bench(
    app: &AppHandle,
    shared: &Arc<Shared>,
    settings: &Settings,
    mode: Mode,
    generation: u64,
) {
    let current = &shared.picks_gen;
    let (mine, mut ids) = {
        let sel = shared.select.lock().await;
        (
            sel.me.as_ref().map_or(0, Me::current_champion),
            sel.draft
                .as_ref()
                .map(|d| d.bench.clone())
                .unwrap_or_default(),
        )
    };
    if mine > 0 {
        ids.insert(0, mine);
    }
    let lcu = shared.lcu.read().await.clone();
    if ids.is_empty()
        && let Some(lcu) = lcu
        && let Ok(v) = lcu
            .get("/lol-lobby-team-builder/champ-select/v1/subset-champion-list")
            .await
    {
        ids = champselect::champion_ids(&v);
    }
    let mut seen = std::collections::HashSet::new();
    ids.retain(|id| seen.insert(*id));
    if ids.is_empty() {
        update_if(app, shared, current, generation, |s| s.bench = None).await;
        return;
    }
    update_if(app, shared, current, generation, |s| {
        let mut b = s.bench.take().unwrap_or_default();
        b.loading = true;
        s.bench = Some(b);
    })
    .await;
    let option = |id: i64| BenchOption {
        champion_id: id,
        mine: id == mine,
        wr: None,
        games: 0,
        combos: 0,
        strong: false,
    };
    let mut advice = BenchAdvice {
        options: ids.into_iter().map(option).collect(),
        ..Default::default()
    };
    if mode == Mode::Mayhem {
        let assets = shared.assets.read().await.clone();
        match shared.mayhem.get().await {
            Ok(data) => {
                for o in &mut advice.options {
                    if let Some(c) = assets.as_ref().and_then(|a| a.champion(o.champion_id)) {
                        (o.combos, o.strong) = data.combo_count(&c.alias);
                    }
                }
            }
            Err(e) => advice.note = Some(e),
        }
    } else {
        let q = query(settings, Ep::List, String::new(), None, None).into_aram();
        match fetch(shared, &q, extra::parse_list).await {
            Ok(list) => {
                for o in &mut advice.options {
                    if let Some(e) = list.get(o.champion_id) {
                        (o.wr, o.games) = (Some(e.wr), e.games);
                    }
                }
                advice.page_url = Some(q.page_url());
            }
            Err(e) => advice.note = Some(crate::t!("tierList.unavailable", error = e)),
        }
    }
    sort_bench(&mut advice.options);
    update_if(app, shared, current, generation, |s| s.bench = Some(advice)).await;
}

/// Cartas do ARAM: Desordem para o campeão em tela (e para o overlay, se é o seu). Nos outros
/// modos, limpa. Só aqui e no banco a base do arammayhem.com é consultada (cache de 12 h).
///
/// `path` = a ordem de compra do build em tela, quando ele já chegou (antes, só o campeão).
pub(super) async fn refresh_cards(
    app: &AppHandle,
    shared: &Arc<Shared>,
    mode: Mode,
    champ: crate::assets::Champion,
    generation: u64,
    path: Option<&[i64]>,
) {
    let current = &shared.cards_gen;
    if mode != Mode::Mayhem {
        update_if(app, shared, current, generation, |s| s.cards = None).await;
        return;
    }
    // O estilo escolhido é do campeão em tela: outro campeão começa no automático.
    let choice = update_if(app, shared, current, generation, |s| {
        let choice = (s.cards.as_ref())
            .filter(|c| c.champion_id == champ.id)
            .and_then(|c| c.choice);
        if path.is_none() {
            s.cards = Some(CardAdvice {
                champion_id: champ.id,
                loading: true,
                choice,
                ..Default::default()
            });
        }
        choice
    })
    .await
    .flatten();
    if let Some(path) = path {
        shared.overlay.set_shown_path(&champ.alias, path.to_vec());
    }
    let data = shared.mayhem.get().await;
    let assets = shared.assets.read().await.clone();
    let advice = match (data, assets) {
        (Ok(data), Some(assets)) => {
            let build = choice
                .map(Profile::of_style)
                .or_else(|| Profile::of_path(path?, &assets));
            let cards = Arc::new(data.rank(&champ, &assets, Lang::current(), build.as_ref()));
            shared.overlay.set_cards(&champ.alias, cards.clone());
            CardAdvice {
                champion_id: champ.id,
                cards: Some(cards),
                choice,
                ..Default::default()
            }
        }
        (Err(e), _) => CardAdvice {
            champion_id: champ.id,
            note: Some(e),
            choice,
            ..Default::default()
        },
        (Ok(_), None) => CardAdvice {
            champion_id: champ.id,
            note: Some(crate::t!("import.assetsNotLoaded")),
            choice,
            ..Default::default()
        },
    };
    update_if(app, shared, current, generation, |s| {
        // A conta sem build não passa por cima da que já tem (as duas saem da mesma busca).
        let ready = s.cards.as_ref().and_then(|c| c.cards.as_ref());
        if path.is_none() && ready.is_some_and(|c| c.champion_id == champ.id && c.by_build) {
            return;
        }
        s.cards = Some(advice);
    })
    .await;
}

/// Estilo de build escolhido na janela para as cartas (`None` = o da build em tela): vale para o
/// campeão em tela e, se é o seu, para o overlay até os itens comprados dizerem outra coisa.
pub async fn set_card_style(app: &AppHandle, shared: &Arc<Shared>, style: Option<Style>) {
    let (mode, champion_id) = {
        let s = shared.snapshot.lock().await;
        (s.mode, s.champion_id)
    };
    let assets = shared.assets.read().await.clone();
    let Some(champ) = assets.and_then(|a| a.champion(champion_id).cloned()) else {
        return;
    };
    shared.overlay.set_style(&champ.alias, style);
    let generation = update(app, shared, |s| {
        if let Some(c) = s.cards.as_mut() {
            c.choice = style;
        }
        next_gen(&shared.cards_gen)
    })
    .await;
    let path = shown_path(shared, champion_id).await;
    refresh_cards(app, shared, mode, champ, generation, Some(&path)).await;
}

/// Cartas do campeão da partida (o overlay pede a cada mudança da sua build, e quando o app não viu a
/// seleção ou a última troca).
pub async fn cards_for(
    shared: &Shared,
    alias: &str,
    build: Option<&Profile>,
) -> Option<Arc<Cards>> {
    let assets = shared.assets.read().await.clone()?;
    let champ = assets
        .champions
        .values()
        .find(|c| c.alias.eq_ignore_ascii_case(alias))?;
    let data = shared.mayhem.get().await.ok()?;
    Some(Arc::new(data.rank(champ, &assets, Lang::current(), build)))
}
