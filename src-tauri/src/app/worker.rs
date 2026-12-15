//! Laço principal: espera o cliente, assina o WebSocket e reage às fases.

use super::Shared;
use super::ban_advice::refresh_bans;
use super::icons::prefetch_icons;
use super::pick_advice::refresh_picks;
use super::session::{Selection, handle_session};
use super::snapshot::{enter_champ_select, enter_game, next_gen, update, update_if};
use crate::assets::Assets;
use crate::i18n::{self, Lang};
use crate::lcu::ws::{self, LcuEvent};
use crate::lcu::{self, Lcu};
use crate::mode::Mode;
use serde_json::Value;
use std::sync::atomic::Ordering;
use std::sync::{Arc, PoisonError};
use std::time::Duration;
use tauri::{AppHandle, Manager};
use tokio::sync::mpsc;

/// Recalcula o idioma pelas configurações; se mudou, avisa a janela (que recarrega os textos),
/// troca o menu da bandeja e refaz as notas de bans e picks no idioma novo.
pub async fn apply_locale(app: &AppHandle, shared: &Arc<Shared>) {
    // Troca com as configurações travadas: duas chamadas juntas aplicam na ordem em que leram.
    let changed = {
        let s = shared.settings.lock().await;
        i18n::set_current(s.locale(shared.system_locale.as_deref()))
    };
    if !changed {
        return;
    }
    // O idioma em vigor agora (não o lido acima): a última escrita no snapshot é sempre o atual.
    update(app, shared, |s| s.locale = Lang::current().locale.into()).await;
    crate::refresh_tray(app).await;
    let (app, shared) = (app.clone(), shared.clone());
    tauri::async_runtime::spawn(async move {
        refresh_bans(&app, &shared).await;
        refresh_picks(&app, &shared).await;
    });
}

/// Idioma do cliente (só GET): guarda nas configurações para abrir no mesmo idioma sem ele.
/// `RegionLocale {locale, region, webLanguage, webRegion}` (schema do LCU); usamos `locale`.
async fn detect_locale(app: &AppHandle, shared: &Arc<Shared>, client: &Lcu) {
    let Ok(v) = client.get("/riotclient/region-locale").await else {
        return;
    };
    let Some(locale) = v
        .get("locale")
        .and_then(Value::as_str)
        .and_then(|l| i18n::supported(l).or_else(|| i18n::from_tag(l)))
    else {
        return;
    };
    {
        let mut s = shared.settings.lock().await;
        if s.client_locale == locale {
            return;
        }
        s.client_locale = locale.into();
        let _ = s.save(&shared.settings_path);
    }
    apply_locale(app, shared).await;
}

/// Laço principal (roda o tempo todo; leve quando o cliente está fechado ou em partida).
pub async fn worker(app: AppHandle) {
    let shared = app.state::<Arc<Shared>>().inner().clone();
    loop {
        let Some(creds) = lcu::discover() else {
            disconnect(&app, &shared).await;
            tokio::time::sleep(Duration::from_secs(5)).await;
            continue;
        };
        let Ok(client) = Lcu::new(&creds) else {
            tokio::time::sleep(Duration::from_secs(5)).await;
            continue;
        };
        // O lockfile aparece antes da API responder enquanto o cliente abre.
        if client.get("/lol-gameflow/v1/gameflow-phase").await.is_err() {
            tokio::time::sleep(Duration::from_secs(3)).await;
            continue;
        }
        match Assets::load(&client).await {
            Ok(a) => {
                let a = Arc::new(a);
                *shared.assets.write().await = Some(a.clone());
                // Cópia para usar sem o cliente e os ícones da janela, em segundo plano (o laço
                // segue para a fase e a sessão). Reconectou no meio da anterior: a velha para
                // (as duas baixariam os mesmos ícones).
                let task = {
                    let shared = shared.clone();
                    tokio::spawn(async move {
                        let _ = a.save_cached(&shared.data_dir.join("assets.json"));
                        prefetch_icons(&shared, &a).await
                    })
                };
                let old = shared
                    .prefetch
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .replace(task.abort_handle());
                if let Some(old) = old {
                    old.abort();
                }
            }
            Err(e) => {
                update(&app, &shared, |s| {
                    s.error = Some(crate::t!("err.clientData", error = e))
                })
                .await;
                tokio::time::sleep(Duration::from_secs(3)).await;
                continue;
            }
        }
        *shared.lcu.write().await = Some(client.clone());
        detect_locale(&app, &shared, &client).await;
        update(&app, &shared, |s| {
            s.connected = true;
            s.error = None;
        })
        .await;
        // Assina antes de ler a fase e a sessão: o que mudar depois da leitura chega como evento
        // (antes, uma troca de fase durante o carregamento dos dados do cliente se perdia).
        let (tx, mut rx) = mpsc::channel(64);
        let Ok(events) = ws::subscribe(&creds, tx).await else {
            disconnect(&app, &shared).await;
            tokio::time::sleep(Duration::from_secs(3)).await;
            continue;
        };
        let ws_task = tokio::spawn(events);
        refresh_jungle_timers(&app, &shared).await;
        let phase = match client.get("/lol-gameflow/v1/gameflow-phase").await {
            Ok(Value::String(p)) => p,
            _ => "None".into(),
        };
        handle_phase(&app, &shared, &phase).await;
        {
            // Elo e histórico em segundo plano (o histórico do cliente leva alguns segundos).
            let (app, shared) = (app.clone(), shared.clone());
            tauri::async_runtime::spawn(async move {
                crate::career::refresh(&app, &shared, crate::career::OPGG_EVERY).await
            });
        }
        if phase == "ChampSelect"
            && let Ok(sess) = client.get("/lol-champ-select/v1/session").await
        {
            handle_session(&app, &shared, Some(sess)).await;
        }
        while let Some(ev) = rx.recv().await {
            match ev {
                LcuEvent::Phase(p) => handle_phase(&app, &shared, &p).await,
                LcuEvent::ChampSelect(s) => handle_session(&app, &shared, s).await,
                LcuEvent::AllTimers(on) => show_jungle_timers(&app, &shared, on).await,
            }
        }
        let _ = ws_task.await;
        disconnect(&app, &shared).await;
        tokio::time::sleep(Duration::from_secs(3)).await;
    }
}

async fn disconnect(app: &AppHandle, shared: &Shared) {
    let was = shared.lcu.write().await.take().is_some();
    {
        let mut sel = shared.select.lock().await;
        sel.me = None;
        sel.draft = None;
    }
    if was || shared.snapshot.lock().await.connected {
        update(app, shared, |s| {
            s.connected = false;
            s.phase = "None".into();
            s.live_rule = None;
            s.in_champ_select = false;
            s.banning = false;
            s.can_ban = false;
            s.can_pick = false;
            s.my_champion = 0;
            s.locked = false;
        })
        .await;
    }
}

/// Modo da sala aberta no cliente (só GET). `None` = sem sala ou sem resposta.
async fn read_mode(shared: &Shared) -> Option<Mode> {
    let lcu = shared.lcu.read().await.clone()?;
    let gs = lcu.get("/lol-gameflow/v1/session").await.ok()?;
    Mode::from_session(&gs)
}

/// Ao entrar no lobby, o evento da fase chega antes de a sessão ter a fila e o mapa (visto no cliente
/// em 2026-11-30): tenta de novo por alguns segundos, enquanto a fase continuar "Lobby".
fn retry_lobby_mode(app: &AppHandle, shared: &Arc<Shared>) {
    let (app, shared) = (app.clone(), shared.clone());
    tauri::async_runtime::spawn(async move {
        for _ in 0..5 {
            tokio::time::sleep(Duration::from_millis(800)).await;
            let mode = read_mode(&shared).await;
            if shared.snapshot.lock().await.phase != "Lobby" {
                return;
            }
            if let Some(mode) = mode {
                eprintln!("[modo] {mode:?} (lobby)");
                // A fase pode ter mudado entre a conferência e aqui: quem manda é a seleção.
                update(&app, &shared, |s| {
                    if s.phase == "Lobby" {
                        s.mode = mode;
                    }
                })
                .await;
                return;
            }
        }
    });
}

async fn handle_phase(app: &AppHandle, shared: &Arc<Shared>, phase: &str) {
    // Diagnóstico no terminal (`npm run tauri dev`).
    eprintln!("[fase] {phase}");
    // O modo da sala: já no lobby (para a busca), de novo na seleção e, se o app abriu no meio da
    // partida, nela.
    if matches!(
        phase,
        "Lobby" | "Matchmaking" | "ReadyCheck" | "ChampSelect" | "GameStart" | "InProgress"
    ) {
        match read_mode(shared).await {
            Some(mode) => {
                eprintln!("[modo] {mode:?}");
                update(app, shared, |s| s.mode = mode).await;
            }
            None if phase == "Lobby" => retry_lobby_mode(app, shared),
            None => {}
        }
    }
    match phase {
        "ChampSelect" => {
            shared.overlay.new_selection();
            *shared.select.lock().await = Selection::default();
            // Overlay: em tela cheia exclusiva ele não aparece. O jogo ainda está fechado aqui.
            let overlay_on = shared.settings.lock().await.overlay.enabled;
            let switched = overlay_on && crate::overlay::ensure_borderless();
            update(app, shared, |s| {
                enter_champ_select(s, shared, phase, switched);
            })
            .await;
            crate::show_main(app);
        }
        "GameStart" | "InProgress" | "Reconnect" => {
            let rule = crate::career::live_rule(shared).await;
            update(app, shared, |s| enter_game(s, phase, rule)).await;
            start_lineup(app, shared).await;
            // Overlay: o laço espera a API da partida responder e termina com a partida.
            let (app, shared) = (app.clone(), shared.clone());
            tauri::async_runtime::spawn(async move { crate::overlay::run(app, shared).await });
        }
        _ => {
            next_gen(&shared.lineup_gen);
            update(app, shared, |s| {
                s.phase = phase.into();
                s.live_rule = None;
                // Só quem o jogo mostrava (sem nomes) fica, para o placar do fim.
                if let Some(l) = s.lineup.take().filter(|l| l.game_id > 0)
                    && let Ok(mut last) = shared.last_shown.lock()
                {
                    *last = Some(l.shown());
                }
            })
            .await;
            // Depois da partida: a opção pode ter sido trocada dentro do jogo.
            refresh_jungle_timers(app, shared).await;
            if matches!(phase, "WaitingForStats" | "PreEndOfGame" | "EndOfGame") {
                let (app, shared) = (app.clone(), shared.clone());
                tauri::async_runtime::spawn(crate::career::game_ended(app, shared));
            }
        }
    }
}

/// Os times da partida para a janela (`lineup.rs`): uma busca por partida (GameStart e InProgress chegam
/// os dois), que para quando a fase sai da partida.
async fn start_lineup(app: &AppHandle, shared: &Arc<Shared>) {
    let mine = {
        let mut snap = shared.snapshot.lock().await;
        if snap.lineup.is_some() {
            return;
        }
        snap.lineup = Some(crate::lineup::Lineup {
            loading: true,
            ..Default::default()
        });
        next_gen(&shared.lineup_gen)
    };
    // O lado era da partida anterior: o overlay só desempata pelo desta (`overlay::find_me`).
    shared.overlay.set_side(None);
    let Some(lcu) = shared.lcu.read().await.clone() else {
        return;
    };
    let (app, shared) = (app.clone(), shared.clone());
    tauri::async_runtime::spawn(async move {
        let gen_ = &shared.lineup_gen;
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
        let reading = crate::lineup::run(
            lcu,
            || gen_.load(Ordering::SeqCst) == mine,
            move |l| {
                let _ = tx.send(l);
            },
        );
        let showing = async {
            while let Some(l) = rx.recv().await {
                if gen_.load(Ordering::SeqCst) == mine {
                    shared.overlay.set_side(l.side);
                }
                update_if(&app, &shared, gen_, mine, |s| s.lineup = Some(l)).await;
            }
        };
        futures_util::future::join(reading, showing).await;
    });
}

/// Lê do cliente (só GET) a opção dos timers da selva e mostra na janela.
async fn refresh_jungle_timers(app: &AppHandle, shared: &Shared) {
    let lcu = shared.lcu.read().await.clone();
    let Some(lcu) = lcu else { return };
    if let Some(on) = crate::game_settings::read(&lcu).await {
        show_jungle_timers(app, shared, on).await;
    }
}

async fn show_jungle_timers(app: &AppHandle, shared: &Shared, on: bool) {
    if shared.snapshot.lock().await.jungle_timers != Some(on) {
        update(app, shared, |s| s.jungle_timers = Some(on)).await;
    }
}

/// Clique na caixa: troca a opção no cliente. Dando errado, a janela volta ao valor em uso.
pub async fn set_jungle_timers(app: &AppHandle, shared: &Shared, on: bool) -> Result<(), String> {
    let lcu = shared.client().await?;
    let result = crate::game_settings::set(&lcu, on).await;
    match &result {
        Ok(now) => show_jungle_timers(app, shared, *now).await,
        Err(_) => refresh_jungle_timers(app, shared).await,
    }
    result.map(drop)
}
