//! Laço da partida: a cada 1 s lê a API da partida, acha você, monta o quadro e manda para a
//! janela; começa o scout, a leitura das cartas e a busca das médias da comparação ao vivo.

use super::frame::{Frame, Inputs, build_frame, teams};
use super::me::Me;
use super::{
    Board, Grab, LABEL, LAST, OverlayState, RETRY, RIFT_GAME_MODE, RIFT_MAP, Scan, VersusKey,
    close_window, in_game, input, lock, offers, place_window, read_game_cfg,
};
use crate::app::Shared;
use crate::assets::Assets;
use crate::enemy_spells;
use crate::fit::Profile;
use crate::hud;
use crate::live::{self, Game, Team};
use crate::lola::averages;
use crate::mode::MAYHEM_GAME_MODE;
use crate::scout::{self, Scouting};
use crate::settings::OverlaySettings;
use crate::versus;
use crate::win32::{self as win, GameRect};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

/// Diagnóstico no terminal (`npm run tauri dev`): só quando a mensagem muda, sem nomes.
fn note(last: &mut String, msg: &str) {
    if last != msg {
        eprintln!("[overlay] {msg}");
        msg.clone_into(last);
    }
}

/// Aviso do modo de vídeo: em tela cheia exclusiva o Windows não desenha janela nenhuma por cima.
fn window_mode_note(cfg: &hud::GameCfg) -> String {
    match cfg.window_mode {
        Some(0) => "game.cfg: WindowMode=0 (tela cheia). Janela nenhuma aparece por cima do jogo \
                    nesse modo; o app troca para \"Sem bordas\" na próxima seleção de campeões"
            .into(),
        Some(m) => format!("game.cfg: WindowMode={m}"),
        None => "game.cfg: sem WindowMode (arquivo não achado?)".into(),
    }
}

/// Seu campeão na partida e o perfil da sua build agora, se faltam as cartas dele ou se a build
/// mudou desde a última ordem.
pub(super) fn cards_wanted(
    me: &Me,
    game: &Game,
    assets: &Assets,
) -> Option<(String, Option<Profile>)> {
    let p = me.find(game)?;
    let owned: Vec<i64> = p.items.iter().map(|(id, _)| *id).collect();
    // A build planejada é do campeão da seleção: se ele mudou, só vale o que está na mochila.
    let plan = me
        .alias
        .as_deref()
        .is_some_and(|a| a.eq_ignore_ascii_case(&p.alias))
        .then(|| me.plan(assets))
        .flatten();
    let build = Profile::of_game(&owned, plan, assets);
    let same =
        me.cards_of(&p.alias).is_some() && me.cards_build == build.as_ref().map(Profile::rounded);
    (!same).then(|| (p.alias.clone(), build))
}

/// Os feitiços inimigos clicáveis agora. `None` = desligado, no modo de ajuste (a janela recebe o
/// clique), fora do Summoner's Rift ou sem saber qual é o seu time.
pub(super) fn board(
    game: &Game,
    me: &Me,
    assets: Option<&Assets>,
    settings: &OverlaySettings,
    rect: GameRect,
    edit: bool,
) -> Option<Board> {
    if !settings.enabled || !settings.spells || edit || game.map != RIFT_MAP {
        return None;
    }
    let my_team = me.find(game)?.team;
    let (_, enemies) = teams(game, my_team);
    Some(Board {
        rect,
        slots: enemy_spells::slots(&enemies, assets?, f64::from(rect.w), f64::from(rect.h)),
        time: game.time,
        at: Instant::now(),
        copy: settings.spells_copy,
    })
}

/// A janela no lugar do jogo: cria ou move só quando o lugar ou o modo de ajuste mudam, ou se ela
/// não existe (a criação falhou ou alguém a fechou).
fn ensure_window(
    app: &AppHandle,
    rect: GameRect,
    edit: bool,
    placed: &mut Option<(GameRect, bool)>,
) {
    let geometry = GameRect {
        foreground: false,
        ..rect
    };
    if *placed != Some((geometry, edit)) || app.get_webview_window(LABEL).is_none() {
        place_window(app, rect, edit);
        *placed = Some((geometry, edit));
    }
}

/// Começa a busca do scout (uma por partida; ela para sozinha quando a partida acaba). `false` = sem
/// o cliente: tenta de novo na próxima volta.
async fn start_scout(shared: &Arc<Shared>, st: &Arc<OverlayState>, session: u32) -> bool {
    let Some(lcu) = shared.lcu.read().await.clone() else {
        return false;
    };
    let alias = lock(&st.me).alias.clone();
    let assets = shared.assets.read().await.clone();
    let champion = alias.zip(assets).and_then(|(alias, assets)| {
        assets
            .champions
            .iter()
            .find(|(_, c)| c.alias.eq_ignore_ascii_case(&alias))
            .map(|(id, _)| *id)
    });
    let st = st.clone();
    let opgg = shared.settings.lock().await.overlay.opgg;
    tauri::async_runtime::spawn(async move {
        let running = || st.session.load(Ordering::SeqCst) == session;
        let with = |f: &mut dyn FnMut(&mut Scouting)| {
            let mut s = lock(&st.scout);
            // Conferido com a trava na mão: a partida seguinte zera o scout com ela.
            if running() {
                f(&mut s);
            }
        };
        scout::run(lcu, champion.unwrap_or(0), opgg, running, with).await;
    });
    true
}

/// As médias que a comparação ao vivo quer agora. `None` = desligada, fora das partidas normais do
/// Summoner's Rift, sem saber quem é você ou sem rota (personalizada, treino).
pub(super) fn versus_wanted(me: &Me, game: &Game, settings: &OverlaySettings) -> Option<VersusKey> {
    if !settings.versus || game.map != RIFT_MAP || game.mode != RIFT_GAME_MODE {
        return None;
    }
    let p = me.find(game)?;
    Some(VersusKey {
        alias: p.alias.clone(),
        lane: versus::lane(&p.position)?,
        tier: settings.versus_tier.clone(),
    })
}

/// Busca as médias (uma requisição ao lolalytics por campeão, lane e elo, com o cache de sempre).
async fn fetch_versus(shared: &Shared, st: &OverlayState, session: u32, key: VersusKey) {
    let tier = match versus::TIERS.iter().find(|t| **t == key.tier) {
        Some(tier) => *tier,
        // "same" = o seu elo; "" = o seguinte.
        None => {
            // Só o número da fila: na flex vale o elo da flex.
            let queue = match shared.lcu.read().await.clone() {
                Some(lcu) => lcu.get("/lol-gameflow/v1/session").await.ok(),
                None => None,
            }
            .and_then(|s| s.pointer("/gameData/queue/id")?.as_i64())
            .unwrap_or(0);
            match key.tier.as_str() {
                "same" => crate::career::same_tier(shared, queue).await,
                _ => crate::career::next_tier(shared, queue).await,
            }
        }
    };
    let slug = crate::assets::lolalytics_slug(&key.alias);
    match averages::fetch(&shared.lola, &slug, key.lane, tier).await {
        Ok(Some(r)) => {
            let mut versus = lock(&st.versus);
            // A partida pode ter acabado durante a busca: a seguinte começa vazia.
            if st.session.load(Ordering::SeqCst) == session {
                *versus = Some((key, r));
            }
        }
        Ok(None) => eprintln!("[overlay] comparação: poucas partidas em {tier}"),
        Err(e) => eprintln!("[overlay] comparação: {e}"),
    }
}

/// O scout de agora para o quadro. `game` = a partida e o seu lado (não há no carregamento).
fn scout_view(
    st: &OverlayState,
    game: Option<(&Game, Team)>,
    assets: Option<&Assets>,
) -> Option<scout::View> {
    let alias = |id| assets?.champion(id).map(|c| c.alias.clone());
    lock(&st.scout).view(game, &alias)
}

/// Uma partida: até a fase sair de `GameStart`/`InProgress`/`Reconnect`.
pub(super) async fn follow_game(
    app: &AppHandle,
    shared: &Arc<Shared>,
    st: &Arc<OverlayState>,
    http: &reqwest::Client,
) {
    // Nada da partida anterior: gráfico, tecla segurada, primeiro plano. O modo de ajuste aberto
    // antes da partida também sai: com ele a janela pega o mouse na tela toda e o clique não chega
    // ao jogo (na partida, ele só liga pela bandeja ou pelas configurações).
    st.edit.store(false, Ordering::Relaxed);
    lock(&st.history).clear();
    st.tab.store(false, Ordering::Relaxed);
    st.foreground.store(false, Ordering::Relaxed);
    *lock(&st.scan) = None;
    st.clear_board();
    lock(&st.spells).clear();
    *lock(&st.versus) = None;
    *lock(&st.grab) = Grab::default();
    let session = {
        let mut scout = lock(&st.scout);
        *scout = Scouting::default();
        st.session.fetch_add(1, Ordering::SeqCst).wrapping_add(1)
    };
    input::watch_scoreboard(app, st, session);
    // Cartas oferecidas: a leitura da tela roda em outra thread.
    offers::start(app, shared, st, session).await;
    let mut placed: Option<(GameRect, bool)> = None;
    let cfg_path = crate::lcu::game_cfg_path();
    let cfg = read_game_cfg(cfg_path.as_deref());
    let mut hud_cfg = cfg.hud;
    let (mut last_state, mut last_mode) = (String::new(), String::new());
    let mut last_state_frame = String::new();
    eprintln!("[overlay] partida: laço começou");
    note(&mut last_mode, &window_mode_note(&cfg));
    let mut ticks: u32 = 0;
    // Campeão, build e volta da última vez que pedimos as cartas (a base pode falhar: tenta de novo).
    let mut cards_asked: Option<(String, Option<[u8; 7]>, u32)> = None;
    // Médias pedidas por último e em que volta (a busca pode falhar: tenta de novo).
    let mut versus_asked: Option<(VersusKey, u32)> = None;
    // Scout: já pedido nesta partida; e se a API já respondeu (o carregamento acabou).
    let (mut scout_asked, mut started) = (false, false);
    // Foco e avisos de conquista: o seu progresso visto no começo da partida.
    let mut tracker = crate::progress::Live::new(crate::career::live_plan(shared).await);
    loop {
        if !in_game(&shared.snapshot.lock().await.phase) {
            break;
        }
        let settings = shared.settings.lock().await.overlay.clone();
        let edit = st.editing();
        st.key.store(settings.scoreboard_key, Ordering::Relaxed);
        if !settings.enabled && !edit {
            crate::web::sync(app, &settings, None, false);
            note(&mut last_state, "desligado nas configurações");
            *lock(&st.scan) = None;
            st.clear_board();
            if placed.take().is_some() {
                close_window(app);
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
            continue;
        }
        // O game.cfg muda quando você mexe nas opções do jogo: relê a cada 5 s.
        ticks = ticks.wrapping_add(1);
        if ticks.is_multiple_of(5) {
            let cfg = read_game_cfg(cfg_path.as_deref());
            hud_cfg = cfg.hud;
            note(&mut last_mode, &window_mode_note(&cfg));
        }
        if settings.enabled && settings.scout && !scout_asked {
            scout_asked = start_scout(shared, st, session).await;
        }
        let game = live::fetch(http).await.and_then(live::parse);
        started |= game.is_some();
        let (game, rect) = match (game, win::game_rect()) {
            (Some(game), Some(rect)) => (game, rect),
            (game, rect) => {
                note(
                    &mut last_state,
                    if game.is_none() {
                        "API da partida (127.0.0.1:2999) sem resposta: tela de carregamento?"
                    } else {
                        "janela \"League of Legends (TM) Client\" não achada (ou minimizada)"
                    },
                );
                st.foreground.store(false, Ordering::Relaxed);
                *lock(&st.scan) = None;
                st.clear_board();
                crate::web::sync(app, &settings, rect, edit);
                // Tela de carregamento: só o scout (a API da partida ainda não responde).
                let assets = shared.assets.read().await.clone();
                let loading = rect
                    .filter(|_| !started && settings.scout)
                    .and_then(|r| Some((r, scout_view(st, None, assets.as_deref())?)));
                let mut frame = Frame {
                    settings,
                    edit,
                    ..Default::default()
                };
                if let Some((r, view)) = loading {
                    lock(&st.grab).origin = (r.x, r.y);
                    ensure_window(app, r, edit, &mut placed);
                    frame.width = f64::from(r.w);
                    frame.height = f64::from(r.h);
                    frame.scale = hud::ui_scale(frame.width, frame.height);
                    frame.visible = r.foreground || edit;
                    frame.scout = Some(view);
                    frame.loading = true;
                }
                if placed.is_some() {
                    let _ = app.emit_to(LABEL, "overlay", &frame);
                    *lock(&LAST) = Some(frame);
                }
                tokio::time::sleep(Duration::from_secs(1)).await;
                continue;
            }
        };
        st.foreground.store(rect.foreground, Ordering::Relaxed);
        lock(&st.grab).origin = (rect.x, rect.y);
        ensure_window(app, rect, edit, &mut placed);
        crate::web::sync(app, &settings, Some(rect), edit);
        if (settings.cards || settings.offered)
            && game.mode == MAYHEM_GAME_MODE
            && let Some(assets) = shared.assets.read().await.clone()
            && let Some((alias, build)) = cards_wanted(&lock(&st.me), &game, &assets)
        {
            let key = build.as_ref().map(Profile::rounded);
            let again = cards_asked.as_ref().is_none_or(|(a, b, at)| {
                (a, b) != (&alias, &key) || ticks.wrapping_sub(*at) >= RETRY
            });
            if again {
                cards_asked = Some((alias.clone(), key, ticks));
                let (shared, st) = (shared.clone(), st.clone());
                tauri::async_runtime::spawn(async move {
                    if let Some(cards) =
                        crate::app::cards_for(&shared, &alias, build.as_ref()).await
                    {
                        st.set_game_cards(&alias, cards, key);
                    }
                });
            }
        }
        let assets = shared.assets.read().await.clone();
        let mut frame = {
            let me = lock(&st.me);
            let mayhem = settings.offered && rect.foreground && game.mode == MAYHEM_GAME_MODE;
            *lock(&st.scan) = me
                .find(&game)
                .filter(|_| mayhem)
                .and_then(|p| me.cards_of(&p.alias))
                .map(|cards| Scan {
                    rect,
                    cards: cards.clone(),
                });
            note(
                &mut last_state,
                &format!(
                    "jogo {}x{} em ({}, {}), em primeiro plano: {}; você: {}",
                    rect.w,
                    rect.h,
                    rect.x,
                    rect.y,
                    rect.foreground,
                    match me.find(&game) {
                        Some(p) => p.alias.clone(),
                        None => format!(
                            "NÃO achado (campeão da seleção: {}; {} jogadores; habilidades: {:?})",
                            me.alias.as_deref().unwrap_or("nenhum"),
                            game.players.len(),
                            game.ability_ids
                        ),
                    }
                ),
            );
            build_frame(
                &Inputs {
                    game: &game,
                    me: &me,
                    assets: assets.as_deref(),
                    hud: hud_cfg,
                    settings: &settings,
                    w: f64::from(rect.w),
                    h: f64::from(rect.h),
                },
                &mut lock(&st.history),
            )
        };
        let board = {
            let me = lock(&st.me);
            board(&game, &me, assets.as_deref(), &settings, rect, edit)
        };
        match board {
            Some(b) => frame.spells = st.set_board(b),
            None => st.clear_board(),
        }
        if settings.scout && game.map == RIFT_MAP {
            let mine = lock(&st.me).find(&game).map(|p| p.team);
            frame.scout = scout_view(st, mine.map(|t| (&game, t)), assets.as_deref());
        }
        let wanted = versus_wanted(&lock(&st.me), &game, &settings);
        if let Some(key) = wanted {
            let ready = lock(&st.versus).clone().filter(|(k, _)| *k == key);
            if let Some((_, reference)) = ready {
                let me = lock(&st.me);
                frame.versus = me
                    .find(&game)
                    .and_then(|p| versus::live_view(p, game.time, &reference));
            } else if versus_asked
                .as_ref()
                .is_none_or(|(k, at)| *k != key || ticks.wrapping_sub(*at) >= RETRY)
            {
                versus_asked = Some((key.clone(), ticks));
                let (shared, st) = (shared.clone(), st.clone());
                tauri::async_runtime::spawn(async move {
                    fetch_versus(&shared, &st, session, key).await;
                });
            }
        }
        if !settings.spells {
            lock(&st.spells).clear();
        }
        // Foco e conquistas: só no Rift contra jogadores, só com números seus. O laço anda mesmo
        // com a opção desligada (ligar no meio da partida não inventa o que já passou).
        if game.map == RIFT_MAP && game.mode == RIFT_GAME_MODE {
            let me = lock(&st.me);
            if let Some(p) = me.find(&game) {
                let foe = game.players.iter().find(|x| {
                    x.team != p.team && !p.position.is_empty() && x.position == p.position
                });
                let (goal, toast) = tracker.tick(&crate::progress::LiveInput {
                    time: game.time,
                    me: p,
                    team: game.players.iter().filter(|x| x.team == p.team).collect(),
                    foe,
                    health: game.health,
                    first_blood: game.events.iter().any(|e| e.name == "FirstBlood"),
                    gold: game.gold,
                });
                if settings.goals {
                    frame.goal = goal;
                    frame.toast = toast;
                }
            }
        }
        // No ajuste, o aviso de exemplo mostra onde ele aparece.
        if edit && settings.goals && frame.toast.is_none() {
            frame.toast = Some(crate::progress::preview().1);
        }
        note(
            &mut last_state_frame,
            &format!(
                "quadro: inibidores {:?}, próximo item {:?}, cartas {:?}, build {:?}, feitiços {:?}",
                frame
                    .inhibitors
                    .iter()
                    .map(|t| (t.ally, t.x.round(), t.y.round()))
                    .collect::<Vec<_>>(),
                frame.next_item.as_ref().map(|n| n.id),
                frame.cards.as_ref().map(|c| c.champion_id),
                frame.cards.as_ref().and_then(|c| c.style),
                lock(&st.board).as_ref().map(|b| {
                    b.slots
                        .iter()
                        .map(|s| (s.alias.clone(), s.spell, s.icon.x.round(), s.icon.y.round()))
                        .collect::<Vec<_>>()
                })
            ),
        );
        frame.edit = edit;
        frame.visible = rect.foreground || edit;
        frame.tab = st.tab.load(Ordering::Relaxed) || edit;
        let _ = app.emit_to(LABEL, "overlay", &frame);
        *lock(&LAST) = Some(frame);
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}
