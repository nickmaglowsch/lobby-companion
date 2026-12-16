//! Lobby Companion: importa runas, feitiços e conjuntos de itens do lolalytics na seleção de campeões.
//! A janela abre na seleção e fecha quando a partida começa; na partida, só o overlay (`overlay.rs`)
//! e o ícone na bandeja.

pub mod achievements;
pub mod app;
pub mod assets;
pub mod backup;
pub mod bans;
pub mod career;
pub mod champselect;
pub mod cli;
pub mod commands;
pub mod composition;
pub mod counter;
pub mod enemy_spells;
pub mod fit;
pub mod fsx;
pub mod game;
pub mod game_settings;
#[cfg(test)]
mod guards;
pub mod history;
pub mod hud;
pub mod i18n;
pub mod import;
pub mod lcu;
pub mod lineup;
pub mod live;
pub mod lola;
pub mod main_window;
pub mod matchups;
pub mod mayhem;
pub mod mcp;
pub mod metric;
pub mod mode;
pub mod offer;
pub mod opgg;
pub mod overlay;
pub mod own_runes;
pub mod picks;
pub mod plan;
pub mod polite;
pub mod postgame;
pub mod profile;
pub mod progress;
pub mod replay;
pub mod review;
pub mod scout;
pub mod settings;
pub mod shop;
pub mod store;
pub mod sync_util;
#[cfg(test)]
mod testing;
pub mod themes;
pub mod tiers;
pub mod tray;
pub mod update;
pub mod versus;
pub mod waves;
pub mod web;
pub mod win32;
pub mod winprob;

pub use cli::cli;
pub use main_window::{apply_window_size, show_main};
pub use tray::{refresh_tray, set_tray_update};

use app::{ImportReport, Shared, Snapshot};
use settings::Settings;
use std::future::Future;
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};

use main_window::MAIN;
const STUDIO: &str = "themes";

/// A janela principal desenhou: aparece (ela nasce escondida para não piscar vazia).
#[tauri::command]
fn main_ready(app: AppHandle) {
    main_window::reveal(&app);
}

#[tauri::command]
async fn get_snapshot(shared: State<'_, Arc<Shared>>) -> Result<Snapshot, String> {
    Ok(shared.snapshot.lock().await.clone())
}

#[tauri::command]
async fn get_assets(shared: State<'_, Arc<Shared>>) -> Result<Option<assets::Assets>, String> {
    Ok(shared.assets.read().await.as_deref().cloned())
}

#[tauri::command]
async fn get_settings(shared: State<'_, Arc<Shared>>) -> Result<Settings, String> {
    Ok(shared.settings.lock().await.clone())
}

#[tauri::command]
async fn save_settings(
    app: AppHandle,
    shared: State<'_, Arc<Shared>>,
    mut settings: Settings,
) -> Result<(), String> {
    let (changed, webs, cloud_on) = {
        let mut cur = shared.settings.lock().await;
        let changed = settings::keep_backend_fields(&cur, &mut settings);
        settings
            .save(&shared.settings_path)
            .map_err(|e| e.to_string())?;
        if cur.window_size() != settings.window_size() {
            apply_window_size(&app, settings.window_size());
        }
        shared.store_window(&settings);
        let webs = (cur.overlay.webs != settings.overlay.webs).then(|| settings.overlay.clone());
        let cloud_on = !cur.cloud_backup && settings.cloud_backup;
        *cur = settings;
        (changed, webs, cloud_on)
    };
    // Ligou a cópia na nuvem: a primeira rodada já (cria a chave na conta e sobe).
    if cloud_on {
        let (app, shared) = (app.clone(), shared.inner().clone());
        tauri::async_runtime::spawn(async move { backup::sync(&app, &shared, true).await });
    }
    // Widgets de navegador abertos (partida ou ajuste) mudam já.
    if let Some(overlay) = webs {
        let app = app.clone();
        tauri::async_runtime::spawn_blocking(move || web::resync(&app, &overlay));
    }
    let (champion_id, lane, in_select) = {
        let s = shared.snapshot.lock().await;
        (s.champion_id, s.lane.clone(), s.in_champ_select)
    };
    let redo = changed.redo(champion_id, in_select);
    let shared = shared.inner();
    // Idioma: a janela recebe o locale novo no snapshot; bandeja e notas mudam junto.
    app::apply_locale(&app, shared).await;
    if redo.picks {
        detach(&app, shared, |app, shared| async move {
            app::refresh_picks(&app, &shared).await
        });
    }
    if redo.bans {
        detach(&app, shared, |app, shared| async move {
            app::refresh_bans(&app, &shared).await
        });
    }
    if redo.lookup {
        detach(&app, shared, move |app, shared| async move {
            app::lookup(&app, &shared, champion_id, lane).await
        });
    } else if let Some(scope) = redo.apply {
        detach(&app, shared, move |app, shared| async move {
            app::apply_change(&app, &shared, scope).await
        });
    }
    Ok(())
}

/// Roda `task` em segundo plano com o app e o estado (a janela não espera).
fn detach<F>(app: &AppHandle, shared: &Arc<Shared>, task: impl FnOnce(AppHandle, Arc<Shared>) -> F)
where
    F: Future + Send + 'static,
    F::Output: Send + 'static,
{
    tauri::async_runtime::spawn(task(app.clone(), shared.clone()));
}

#[tauri::command]
async fn lookup(
    app: AppHandle,
    shared: State<'_, Arc<Shared>>,
    champion_id: i64,
    lane: Option<String>,
) -> Result<(), String> {
    detach(&app, &shared, move |app, shared| async move {
        app::lookup(&app, &shared, champion_id, lane).await
    });
    Ok(())
}

/// Build de um campeão da tier list (sem lane e com `aram` = a do ARAM).
#[tauri::command]
async fn open_build(
    app: AppHandle,
    shared: State<'_, Arc<Shared>>,
    champion_id: i64,
    lane: Option<String>,
    aram: bool,
) -> Result<(), String> {
    detach(&app, &shared, move |app, shared| async move {
        app::open_build(&app, &shared, champion_id, lane, aram).await
    });
    Ok(())
}

/// Campeão do outro lado (`None` = build geral). Só muda o que a janela mostra e importa.
#[tauri::command]
async fn set_vs(
    app: AppHandle,
    shared: State<'_, Arc<Shared>>,
    vs_champion_id: Option<i64>,
    vs_lane: Option<String>,
) -> Result<(), String> {
    detach(&app, &shared, move |app, shared| async move {
        app::set_vs(&app, &shared, vs_champion_id, vs_lane).await
    });
    Ok(())
}

/// Modo do build em tela (Summoner's Rift, ARAM, ARAM: Desordem), escolhido na janela.
#[tauri::command]
async fn set_mode(
    app: AppHandle,
    shared: State<'_, Arc<Shared>>,
    mode: mode::Mode,
) -> Result<(), String> {
    detach(&app, &shared, move |app, shared| async move {
        app::set_mode(&app, &shared, mode).await
    });
    Ok(())
}

/// Estilo de build para as cartas do ARAM: Desordem (vazio = o da build em tela).
#[tauri::command]
async fn set_card_style(
    app: AppHandle,
    shared: State<'_, Arc<Shared>>,
    style: Option<fit::Style>,
) -> Result<(), String> {
    detach(&app, &shared, move |app, shared| async move {
        app::set_card_style(&app, &shared, style).await
    });
    Ok(())
}

/// Núcleo escolhido na janela (ids do `builtBootSet3`; vazio = o mais jogado).
#[tauri::command]
async fn set_core(
    app: AppHandle,
    shared: State<'_, Arc<Shared>>,
    ids: Option<Vec<String>>,
) -> Result<(), String> {
    detach(&app, &shared, move |app, shared| async move {
        app::set_core(&app, &shared, ids).await
    });
    Ok(())
}

#[tauri::command]
async fn reimport(app: AppHandle, shared: State<'_, Arc<Shared>>) -> Result<ImportReport, String> {
    app::reimport(&app, &shared).await
}

/// Composição de dano dos dois times e itens defensivos do build em tela (só exibição).
#[tauri::command]
async fn get_composition(
    shared: State<'_, Arc<Shared>>,
    allies: Vec<i64>,
    enemies: Vec<i64>,
) -> Result<composition::Composition, String> {
    let lcu = shared.lcu.read().await.clone();
    let ids: Vec<i64> = allies.iter().chain(&enemies).copied().collect();
    let types = composition::damage_types(lcu.as_ref(), &ids).await;
    let assets = shared.assets.read().await.clone();
    let build = shared.snapshot.lock().await.build.clone();
    let configured = shared.settings.lock().await.min_games;
    let min_games = build
        .as_ref()
        .map_or(configured, |b| b.min_games(configured));
    Ok(composition::summarize(
        &allies,
        &enemies,
        &types,
        build.as_deref(),
        assets.as_deref(),
        min_games,
        i18n::Lang::current(),
    ))
}

/// Seu histórico contra os inimigos da seleção como oponente de rota (só o `profile.json`).
#[tauri::command]
async fn get_matchups(
    shared: State<'_, Arc<Shared>>,
    enemies: Vec<i64>,
) -> Result<Vec<matchups::Record>, String> {
    let enemies: Vec<i64> = enemies.into_iter().take(5).collect();
    Ok(career::matchups(&shared, &enemies).await)
}

/// Plano de jogo da composição (WR por duração do lolalytics). `None` = desligado ou fora da seleção.
#[tauri::command]
async fn get_game_plan(shared: State<'_, Arc<Shared>>) -> Result<Option<plan::GamePlan>, String> {
    Ok(app::game_plan(&shared).await)
}

/// "Seu plano" na seleção: o que as suas partidas guardadas dizem (`history.rs`). `None` = desligado,
/// fora da seleção do Rift ou sem conta vista.
#[tauri::command]
async fn get_history_plan(
    shared: State<'_, Arc<Shared>>,
) -> Result<Option<history::HistoryPlan>, String> {
    Ok(career::history_plan(&shared).await)
}

/// Clique numa sugestão de ban na sua vez: marca e trava o ban no cliente.
#[tauri::command]
async fn ban_champion(shared: State<'_, Arc<Shared>>, champion_id: i64) -> Result<(), String> {
    app::ban_champion(&shared, champion_id).await
}

/// Clique numa sugestão de pick: marca o campeão no cliente, sem travar.
#[tauri::command]
async fn pick_champion(shared: State<'_, Arc<Shared>>, champion_id: i64) -> Result<(), String> {
    app::pick_champion(&shared, champion_id).await
}

/// Liga/desliga a opção "mostrar todos os timers no minimapa" do próprio jogo.
#[tauri::command]
async fn set_jungle_timers(
    app: AppHandle,
    shared: State<'_, Arc<Shared>>,
    on: bool,
) -> Result<(), String> {
    app::set_jungle_timers(&app, &shared, on).await
}

/// Páginas de runas próprias (todas, para a janela e as configurações).
#[tauri::command]
async fn get_own_pages(shared: State<'_, Arc<Shared>>) -> Result<Vec<own_runes::OwnEntry>, String> {
    Ok(app::own_pages(&shared).await)
}

/// Copia a página atual do cliente (GET) como página sua do campeão (nova ou por cima de `page_id`).
#[tauri::command]
async fn save_own_runes(
    app: AppHandle,
    shared: State<'_, Arc<Shared>>,
    champion_id: i64,
    page_id: Option<u32>,
    name: Option<String>,
) -> Result<Vec<own_runes::OwnEntry>, String> {
    app::save_own_runes(&app, shared.inner(), champion_id, page_id, name).await
}

/// Página montada na janela (editor): funciona sem o cliente aberto.
#[tauri::command]
#[allow(clippy::too_many_arguments)]
async fn save_own_runes_page(
    app: AppHandle,
    shared: State<'_, Arc<Shared>>,
    champion_id: i64,
    page_id: Option<u32>,
    name: String,
    primary_style: i64,
    sub_style: i64,
    perks: Vec<i64>,
) -> Result<Vec<own_runes::OwnEntry>, String> {
    app::save_own_runes_page(
        &app,
        shared.inner(),
        champion_id,
        page_id,
        name,
        primary_style,
        sub_style,
        perks,
    )
    .await
}

#[tauri::command]
async fn delete_own_runes(
    app: AppHandle,
    shared: State<'_, Arc<Shared>>,
    champion_id: i64,
    page_id: u32,
) -> Result<Vec<own_runes::OwnEntry>, String> {
    app::delete_own_runes(&app, shared.inner(), champion_id, page_id).await
}

/// "pick" | "win" | "own" (com `page_id`) para o campeão em tela.
#[tauri::command]
async fn choose_runes(
    app: AppHandle,
    shared: State<'_, Arc<Shared>>,
    choice: String,
    page_id: Option<u32>,
) -> Result<Vec<own_runes::OwnEntry>, String> {
    app::choose_runes(&app, shared.inner(), choice, page_id).await
}

/// Último quadro do overlay (a janela pede ao carregar; depois vem pelo evento `overlay`).
#[tauri::command]
fn overlay_frame() -> Option<overlay::Frame> {
    overlay::last_frame()
}

/// Liga/desliga o modo de ajuste do overlay (arrastar as janelinhas).
#[tauri::command]
fn overlay_edit(app: AppHandle, on: bool) {
    overlay::set_edit(&app, on);
}

/// Com a tecla do placar segurada: caixas das janelinhas na tela (pixels físicos da janela do
/// overlay) e se uma está sendo arrastada. O overlay aceita o mouse só em cima delas.
#[tauri::command]
fn overlay_grab(
    state: State<'_, Arc<overlay::OverlayState>>,
    boxes: Vec<overlay::HitBox>,
    dragging: bool,
) {
    state.set_grab(boxes, dragging);
}

/// Posição de uma janelinha do overlay ("cs", "item", "cards", "spells", "scout" ou "goal"), em fração da tela do jogo.
#[tauri::command]
async fn save_overlay_pos(
    shared: State<'_, Arc<Shared>>,
    widget: String,
    x: f64,
    y: f64,
) -> Result<(), String> {
    shared
        .try_edit_settings(|s| settings::set_overlay_pos(s, &widget, x, y))
        .await
}

/// Tamanho de uma janelinha do overlay (as mesmas de `save_overlay_pos`), multiplicando o do tema.
#[tauri::command]
async fn save_overlay_size(
    shared: State<'_, Arc<Shared>>,
    widget: String,
    scale: f64,
) -> Result<(), String> {
    shared
        .try_edit_settings(|s| settings::set_overlay_size(s, &widget, scale))
        .await
}

/// Tela inicial: elo, histórico e a evolução guardada. `None` = nenhuma conta vista ainda.
#[tauri::command]
async fn get_home(shared: State<'_, Arc<Shared>>) -> Result<Option<profile::Home>, String> {
    Ok(career::home(&shared).await)
}

/// Lê de novo do cliente (só GET) o elo e o histórico e, com a opção ligada, o OP.GG (também com o
/// cliente fechado); a janela é avisada pelo evento `career`.
#[tauri::command]
async fn refresh_home(app: AppHandle, shared: State<'_, Arc<Shared>>) -> Result<(), String> {
    let shared = shared.inner().clone();
    career::refresh(&app, &shared, career::OPGG_ASKED).await;
    Ok(())
}

/// O link da página de uma partida sua no OP.GG (`None` = não se sabe ou a opção está desligada).
#[tauri::command]
async fn match_opgg(
    app: AppHandle,
    shared: State<'_, Arc<Shared>>,
    id: i64,
) -> Result<Option<String>, String> {
    let shared = shared.inner().clone();
    Ok(career::match_opgg(&app, &shared, id).await)
}

/// Você contra o próximo elo numa fila (médias do lolalytics).
#[tauri::command]
async fn get_compare(
    shared: State<'_, Arc<Shared>>,
    ladder: profile::Ladder,
) -> Result<profile::Compare, String> {
    career::compare(&shared, ladder).await
}

/// Tier list de uma lane (ou do ARAM, sem lane) no elo escolhido na tela.
#[tauri::command]
async fn get_tier_list(
    shared: State<'_, Arc<Shared>>,
    lane: Option<String>,
    tier: String,
) -> Result<tiers::View, String> {
    tiers::get(&shared, lane, tier).await
}

/// Análise de uma partida sua (tela de fim de partida). `tier`: elo da comparação ("diamond");
/// sem ele, o próximo do seu.
#[tauri::command]
async fn get_review(
    app: AppHandle,
    shared: State<'_, Arc<Shared>>,
    id: i64,
    tier: Option<String>,
) -> Result<review::Review, String> {
    career::review(&app, shared.inner(), id, tier).await
}

/// Foco, pilares, conquistas e recordes (`progress.rs`). `None` = nenhuma conta vista ainda.
#[tauri::command]
async fn get_progress(
    shared: State<'_, Arc<Shared>>,
) -> Result<Option<progress::Progress>, String> {
    Ok(career::progress(&shared).await)
}

/// O que uma partida sua trouxe para o progresso (`None` = sem a timeline ou fora do Rift).
#[tauri::command]
async fn game_progress(
    shared: State<'_, Arc<Shared>>,
    id: i64,
) -> Result<Option<progress::GameProgress>, String> {
    Ok(career::game_progress(&shared, id).await)
}

/// Troca os pilares do foco (1 ou 2); devolve o progresso já com as metas novas.
#[tauri::command]
async fn set_focus(
    app: AppHandle,
    shared: State<'_, Arc<Shared>>,
    pillars: Vec<progress::Pillar>,
) -> Result<Option<progress::Progress>, String> {
    career::set_focus(&app, &shared, &pillars).await
}

/// Os jogadores do placar de uma partida sua (`postgame.rs`), só quando o placar abre. `quick` =
/// só nomes e links (rápido); sem ele, com elo e hábitos.
#[tauri::command]
async fn match_players(
    shared: State<'_, Arc<Shared>>,
    id: i64,
    quick: Option<bool>,
) -> Result<Vec<postgame::MatchPlayer>, String> {
    postgame::players(shared.inner(), id, quick.unwrap_or(false)).await
}

#[tauri::command]
async fn get_update(app: AppHandle) -> Result<Option<update::UpdateInfo>, String> {
    Ok(update::pending(&app).await)
}

#[tauri::command]
async fn check_update(app: AppHandle) -> Result<Option<update::UpdateInfo>, String> {
    update::check(&app).await
}

#[tauri::command]
async fn install_update(app: AppHandle) -> Result<(), String> {
    update::install(&app).await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let app = tauri::Builder::default()
        // Primeiro plugin, como o Tauri pede: abrir o executável com o app já rodando (na bandeja ou
        // não) não cria outra instância; a que já roda só mostra a janela e esta encerra.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show_main(app);
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(update::Pending::default())
        .on_window_event(|window, event| {
            main_window::hide_on_close(window, event);
            update::on_window_event(window, event);
        })
        .register_asynchronous_uri_scheme_protocol("lcu", |ctx, request, responder| {
            let app = ctx.app_handle().clone();
            let path = request.uri().path().to_string();
            tauri::async_runtime::spawn(async move {
                let got = match app.try_state::<Arc<Shared>>() {
                    Some(shared) => app::fetch_icon(&shared, &path).await,
                    None => Err("iniciando".into()),
                };
                let resp = match got {
                    Ok((bytes, ct)) => tauri::http::Response::builder()
                        .header("Content-Type", ct)
                        .header("Cache-Control", "max-age=86400")
                        .body(bytes),
                    Err(_) => tauri::http::Response::builder()
                        .status(404)
                        .body(Vec::new()),
                };
                if let Ok(r) = resp {
                    responder.respond(r);
                }
            });
        })
        .setup(|app| {
            let config_dir = app.path().app_config_dir()?;
            let cache_dir = app.path().app_cache_dir()?.join("lolalytics");
            let shared = Arc::new(Shared::new(config_dir.join("settings.json"), cache_dir));
            app.manage(shared.overlay.clone());
            app.manage(Arc::new(web::Webs::default()));
            {
                // A evolução do OP.GG não espera o cliente abrir (conta da última conexão).
                let (handle, shared) = (app.handle().clone(), shared.clone());
                tauri::async_runtime::spawn(async move {
                    career::opgg_sync(&handle, &shared, career::OPGG_EVERY).await;
                });
            }
            app.manage(shared);
            tray::create_tray(app.handle())?;
            show_main(app.handle());
            tauri::async_runtime::spawn(app::worker(app.handle().clone()));
            tauri::async_runtime::spawn(update::watcher(app.handle().clone()));
            tauri::async_runtime::spawn(store::watch_official(app.handle().clone()));
            tauri::async_runtime::spawn(achievements::watch(app.handle().clone()));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            main_ready,
            get_snapshot,
            get_assets,
            get_settings,
            save_settings,
            lookup,
            open_build,
            set_vs,
            set_mode,
            set_card_style,
            set_core,
            reimport,
            get_composition,
            get_matchups,
            get_game_plan,
            get_history_plan,
            ban_champion,
            pick_champion,
            set_jungle_timers,
            get_own_pages,
            save_own_runes,
            save_own_runes_page,
            delete_own_runes,
            choose_runes,
            overlay_frame,
            overlay_edit,
            overlay_grab,
            save_overlay_pos,
            save_overlay_size,
            web::web_state,
            web::web_set,
            web::web_action,
            store::store_items,
            store::official_themes,
            achievements::achievement_catalog,
            match_players,
            match_opgg,
            store::store_theme,
            store::store_image,
            themes::active_theme,
            themes::list_themes,
            themes::save_theme,
            themes::delete_theme,
            themes::choose_theme,
            themes::open_studio,
            themes::open_themes_folder,
            themes::save_download,
            themes::reset_overlay_pos,
            get_home,
            refresh_home,
            get_compare,
            get_tier_list,
            get_review,
            get_progress,
            game_progress,
            set_focus,
            commands::backup::backup_status,
            commands::backup::backup_now,
            commands::backup::backup_export,
            commands::backup::backup_import,
            commands::backup::backup_choose_folder,
            commands::backup::backup_clear_folder,
            commands::backup::backup_forget_cloud,
            get_update,
            check_update,
            install_update
        ])
        .build(tauri::generate_context!())
        .expect("erro ao iniciar o Lobby Companion");
    app.run(|_app, event| {
        // Fechar a janela não encerra o app (fica na bandeja); "Sair" no menu encerra.
        if let tauri::RunEvent::ExitRequested { api, code, .. } = event
            && code.is_none()
        {
            api.prevent_exit();
        }
    });
}
