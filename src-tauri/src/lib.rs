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
pub mod composition;
pub mod counter;
pub mod enemy_spells;
pub mod fit;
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
pub mod metric;
pub mod mode;
pub mod offer;
pub mod opgg;
pub mod overlay;
pub mod own_runes;
pub mod picks;
pub mod plan;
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
pub mod update;
pub mod versus;
pub mod waves;
pub mod web;
pub mod win32;
pub mod winprob;

use app::{ImportReport, Shared, Snapshot};
use settings::Settings;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, State};

use main_window::MAIN;
const STUDIO: &str = "themes";

/// Tamanho da janela pelo layout escolhido. Lê a cópia atômica do layout: com `try_lock` nas
/// configurações, a janela abria no tamanho padrão quando outra tarefa as estava lendo.
fn window_size(app: &AppHandle) -> (f64, f64, f64, f64) {
    let Some(shared) = app.try_state::<Arc<Shared>>() else {
        return Settings::window_size_for(false, None);
    };
    let theme = *shared.theme_size.lock().unwrap_or_else(|e| e.into_inner());
    Settings::window_size_for(shared.classic_layout.load(Ordering::Relaxed), theme)
}

/// Troca o tamanho da janela aberta quando o layout muda.
fn apply_window_size(app: &AppHandle, size: (f64, f64, f64, f64)) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(w) = handle.get_webview_window(MAIN) {
            let (width, height, min_w, min_h) = size;
            let _ = w.set_min_size(Some(tauri::LogicalSize::new(min_w, min_h)));
            let _ = w.set_size(tauri::LogicalSize::new(width, height));
        }
    });
}

/// Abre (ou traz para frente) a janela (`main_window.rs`: cria só na primeira vez, depois só mostra).
pub fn show_main(app: &AppHandle) {
    main_window::show(app, window_size(app));
}

/// Menu da bandeja; com versão nova, o primeiro item avisa (e abre a janela, onde fica o botão).
fn tray_menu(app: &AppHandle, update: Option<&str>) -> tauri::Result<Menu<tauri::Wry>> {
    let open = MenuItem::with_id(app, "open", t!("tray.open"), true, None::<&str>)?;
    let edit = MenuItem::with_id(
        app,
        "overlay_edit",
        t!("tray.overlayEdit"),
        true,
        None::<&str>,
    )?;
    let themes = MenuItem::with_id(app, "themes", t!("tray.themes"), true, None::<&str>)?;
    let reset = MenuItem::with_id(
        app,
        "theme_reset",
        t!("tray.themeReset"),
        true,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, "quit", t!("tray.quit"), true, None::<&str>)?;
    match update {
        Some(v) => {
            let label = t!("tray.update", version = v.trim_start_matches('v'));
            let up = MenuItem::with_id(app, "update", label, true, None::<&str>)?;
            Menu::with_items(app, &[&up, &open, &edit, &themes, &reset, &quit])
        }
        None => Menu::with_items(app, &[&open, &edit, &themes, &reset, &quit]),
    }
}

/// Mostra (ou tira) o aviso de versão nova no menu e na dica da bandeja.
pub fn set_tray_update(app: &AppHandle, version: Option<&str>) {
    let Some(tray) = app.tray_by_id("tray") else {
        return;
    };
    if let Ok(menu) = tray_menu(app, version) {
        let _ = tray.set_menu(Some(menu));
    }
    let tip = match version {
        Some(v) => t!("tray.tipUpdate", version = v.trim_start_matches('v')),
        None => "Lobby Companion".into(),
    };
    let _ = tray.set_tooltip(Some(tip));
}

/// Menu e dica da bandeja no idioma atual (depois de trocar o idioma).
pub async fn refresh_tray(app: &AppHandle) {
    let version = update::pending(app).await.map(|u| u.version);
    set_tray_update(app, version.as_deref());
}

fn create_tray(app: &AppHandle) -> tauri::Result<()> {
    let menu = tray_menu(app, None)?;
    let mut tray = TrayIconBuilder::with_id("tray")
        .tooltip("Lobby Companion")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, ev| match ev.id().as_ref() {
            "open" | "update" => show_main(app),
            "overlay_edit" => {
                let on = app
                    .try_state::<Arc<overlay::OverlayState>>()
                    .is_some_and(|s| !s.editing());
                overlay::set_edit(app, on);
            }
            "themes" => themes::show_studio(app),
            "theme_reset" => themes::reset(app),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, ev| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = ev
            {
                show_main(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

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

/// O que mudou nas configurações salvas pela janela (o que precisa ser refeito).
#[derive(Debug, Default, PartialEq, Eq)]
struct SettingsChange {
    /// Elo, região ou patch do lolalytics: o build em tela, os bans e os picks.
    filters: bool,
    runes: bool,
    items: bool,
    bans: bool,
    picks: bool,
}

/// A janela manda as configurações inteiras, mas alguns campos são do backend: o idioma do cliente
/// (`detect_locale`), o tema (estúdio, `choose_theme`) e as posições e tamanhos do overlay (a janela
/// do overlay, `save_overlay_pos`/`_size`). Esses ficam como estão em `cur`; o volume vai até 100.
/// Devolve o que mudou.
fn keep_backend_fields(cur: &Settings, settings: &mut Settings) -> SettingsChange {
    settings.client_locale.clone_from(&cur.client_locale);
    settings.theme.clone_from(&cur.theme);
    settings.theme_size = cur.theme_size;
    settings.backup_dir.clone_from(&cur.backup_dir);
    let (o, c) = (&mut settings.overlay, &cur.overlay);
    o.cs_pos = c.cs_pos;
    o.item_pos = c.item_pos;
    o.cards_pos = c.cards_pos;
    o.spells_pos = c.spells_pos;
    o.scout_pos = c.scout_pos;
    o.goal_pos = c.goal_pos;
    o.skill_pos = c.skill_pos;
    o.objectives_pos = c.objectives_pos;
    o.opponent_pos = c.opponent_pos;
    o.stats_pos = c.stats_pos;
    o.trinket_pos = c.trinket_pos;
    o.volume = o.volume.min(100);
    o.sizes.clone_from(&c.sizes);
    web::merge(&mut o.webs, &c.webs);
    let metric = cur.metric != settings.metric;
    SettingsChange {
        filters: cur.tier != settings.tier
            || cur.region != settings.region
            || cur.patch != settings.patch,
        runes: cur.rune_choice != settings.rune_choice,
        items: cur.min_games != settings.min_games || metric,
        bans: cur.suggest_bans != settings.suggest_bans || metric,
        picks: cur.suggest_picks != settings.suggest_picks
            || cur.pick_pool != settings.pick_pool
            || metric,
    }
}

/// Posição de uma janelinha do overlay, em fração da tela do jogo (0 a 1).
fn set_overlay_pos(s: &mut Settings, widget: &str, x: f64, y: f64) -> Result<(), String> {
    // NaN passaria pelo `clamp` e viraria `null` no JSON: o arquivo inteiro deixaria de abrir.
    if !x.is_finite() || !y.is_finite() {
        return Err("posição inválida".into());
    }
    let pos = Some((x.clamp(0.0, 1.0), y.clamp(0.0, 1.0)));
    let o = &mut s.overlay;
    let slot = match widget {
        "cs" => &mut o.cs_pos,
        "item" => &mut o.item_pos,
        "cards" => &mut o.cards_pos,
        "spells" => &mut o.spells_pos,
        "scout" => &mut o.scout_pos,
        "goal" => &mut o.goal_pos,
        "skill" => &mut o.skill_pos,
        "objectives" => &mut o.objectives_pos,
        "opponent" => &mut o.opponent_pos,
        "stats" => &mut o.stats_pos,
        "trinket" => &mut o.trinket_pos,
        _ => return Err(format!("janelinha desconhecida: {widget}")),
    };
    *slot = pos;
    Ok(())
}

/// Tamanho de uma janelinha (multiplica o do tema); 1 = o padrão, que não fica guardado.
fn set_overlay_size(s: &mut Settings, widget: &str, scale: f64) -> Result<(), String> {
    if !settings::OVERLAY_WIDGETS.contains(&widget) {
        return Err(format!("janelinha desconhecida: {widget}"));
    }
    if !scale.is_finite() {
        return Err("tamanho inválido".into());
    }
    let scale = settings::widget_scale(scale);
    if (scale - 1.0).abs() < 1e-3 {
        s.overlay.sizes.remove(widget);
    } else {
        s.overlay.sizes.insert(widget.to_string(), scale);
    }
    Ok(())
}

#[tauri::command]
async fn save_settings(
    app: AppHandle,
    shared: State<'_, Arc<Shared>>,
    mut settings: Settings,
) -> Result<(), String> {
    let (
        filters_changed,
        runes_changed,
        items_changed,
        bans_changed,
        picks_changed,
        webs,
        cloud_on,
    ) = {
        let mut cur = shared.settings.lock().await;
        let changed = keep_backend_fields(&cur, &mut settings);
        settings
            .save(&shared.settings_path)
            .map_err(|e| e.to_string())?;
        let changed = (
            changed.filters,
            changed.runes,
            changed.items,
            changed.bans,
            changed.picks,
        );
        if cur.window_size() != settings.window_size() {
            apply_window_size(&app, settings.window_size());
        }
        shared.store_window(&settings);
        let webs = (cur.overlay.webs != settings.overlay.webs).then(|| settings.overlay.clone());
        let cloud_on = !cur.cloud_backup && settings.cloud_backup;
        *cur = settings;
        (
            changed.0, changed.1, changed.2, changed.3, changed.4, webs, cloud_on,
        )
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
    let shared = shared.inner().clone();
    // Idioma: a janela recebe o locale novo no snapshot; bandeja e notas mudam junto.
    app::apply_locale(&app, &shared).await;
    if picks_changed || filters_changed {
        let (app, shared) = (app.clone(), shared.clone());
        tauri::async_runtime::spawn(async move { app::refresh_picks(&app, &shared).await });
    }
    // Os bans dependem do filtro. Fora da seleção, com campeão em tela, o lookup abaixo já recalcula.
    let lookup_redoes_bans = filters_changed && champion_id > 0 && !in_select;
    if bans_changed || (filters_changed && !lookup_redoes_bans) {
        let (app, shared) = (app.clone(), shared.clone());
        tauri::async_runtime::spawn(async move { app::refresh_bans(&app, &shared).await });
    }
    // Filtro mudou: recarrega o build em tela, que já vai para o cliente.
    if filters_changed && champion_id > 0 {
        tauri::async_runtime::spawn(
            async move { app::lookup(&app, &shared, champion_id, lane).await },
        );
    } else if runes_changed || items_changed {
        let scope = app::Scope {
            runes: runes_changed,
            items: items_changed,
            spells: false,
        };
        tauri::async_runtime::spawn(async move { app::apply_change(&app, &shared, scope).await });
    }
    Ok(())
}

#[tauri::command]
async fn lookup(
    app: AppHandle,
    shared: State<'_, Arc<Shared>>,
    champion_id: i64,
    lane: Option<String>,
) -> Result<(), String> {
    let shared = shared.inner().clone();
    tauri::async_runtime::spawn(async move { app::lookup(&app, &shared, champion_id, lane).await });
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
    let shared = shared.inner().clone();
    tauri::async_runtime::spawn(async move {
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
    let shared = shared.inner().clone();
    tauri::async_runtime::spawn(async move {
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
    let shared = shared.inner().clone();
    tauri::async_runtime::spawn(async move { app::set_mode(&app, &shared, mode).await });
    Ok(())
}

/// Estilo de build para as cartas do ARAM: Desordem (vazio = o da build em tela).
#[tauri::command]
async fn set_card_style(
    app: AppHandle,
    shared: State<'_, Arc<Shared>>,
    style: Option<fit::Style>,
) -> Result<(), String> {
    let shared = shared.inner().clone();
    tauri::async_runtime::spawn(async move { app::set_card_style(&app, &shared, style).await });
    Ok(())
}

/// Núcleo escolhido na janela (ids do `builtBootSet3`; vazio = o mais jogado).
#[tauri::command]
async fn set_core(
    app: AppHandle,
    shared: State<'_, Arc<Shared>>,
    ids: Option<Vec<String>>,
) -> Result<(), String> {
    let shared = shared.inner().clone();
    tauri::async_runtime::spawn(async move { app::set_core(&app, &shared, ids).await });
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
    let mut s = shared.settings.lock().await;
    set_overlay_pos(&mut s, &widget, x, y)?;
    s.save(&shared.settings_path).map_err(|e| e.to_string())
}

/// Tamanho de uma janelinha do overlay (as mesmas de `save_overlay_pos`), multiplicando o do tema.
#[tauri::command]
async fn save_overlay_size(
    shared: State<'_, Arc<Shared>>,
    widget: String,
    scale: f64,
) -> Result<(), String> {
    let mut s = shared.settings.lock().await;
    set_overlay_size(&mut s, &widget, scale)?;
    s.save(&shared.settings_path).map_err(|e| e.to_string())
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

/// Código do problema da cópia do histórico para a janela (`backup.err.<código>`).
fn backup_error(p: backup::Problem) -> String {
    serde_json::to_value(p)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

/// Diálogo de arquivo do Windows na frente da janela principal.
fn backup_dialog(app: &AppHandle) -> tauri_plugin_dialog::FileDialogBuilder<tauri::Wry> {
    use tauri_plugin_dialog::DialogExt;
    let dialog = app.dialog().file();
    match app.get_webview_window(MAIN) {
        Some(w) => dialog.set_parent(&w),
        None => dialog,
    }
}

/// Nome sugerido do arquivo exportado.
const EXPORT_NAME: &str = "lobby-companion-history.json";

/// Como está a cópia do histórico (seção nas configurações).
#[tauri::command]
async fn backup_status(shared: State<'_, Arc<Shared>>) -> Result<backup::Status, String> {
    Ok(shared.backup.status())
}

/// "Copiar agora": uma rodada na hora (pasta e nuvem, o que estiver ligado).
#[tauri::command]
async fn backup_now(
    app: AppHandle,
    shared: State<'_, Arc<Shared>>,
) -> Result<backup::Status, String> {
    let shared = shared.inner().clone();
    backup::sync(&app, &shared, true).await;
    Ok(shared.backup.status())
}

/// Exporta o histórico para um arquivo escolhido no diálogo do Windows. `false` = cancelou.
#[tauri::command]
async fn backup_export(app: AppHandle, shared: State<'_, Arc<Shared>>) -> Result<bool, String> {
    let dialog = backup_dialog(&app)
        .set_file_name(EXPORT_NAME)
        .add_filter("JSON", &["json"]);
    let picked = tauri::async_runtime::spawn_blocking(move || dialog.blocking_save_file())
        .await
        .map_err(|e| e.to_string())?;
    let Some(path) = picked.and_then(|p| p.into_path().ok()) else {
        return Ok(false);
    };
    backup::export(&shared, &path).await.map_err(backup_error)?;
    Ok(true)
}

/// Importa um histórico (exportado ou de outro PC) e junta ao deste. `None` = cancelou; senão,
/// quantas partidas entraram.
#[tauri::command]
async fn backup_import(
    app: AppHandle,
    shared: State<'_, Arc<Shared>>,
) -> Result<Option<usize>, String> {
    let dialog = backup_dialog(&app).add_filter("JSON", &["json"]);
    let picked = tauri::async_runtime::spawn_blocking(move || dialog.blocking_pick_file())
        .await
        .map_err(|e| e.to_string())?;
    let Some(path) = picked.and_then(|p| p.into_path().ok()) else {
        return Ok(None);
    };
    let added = backup::import(&shared, &path).await.map_err(backup_error)?;
    let _ = tauri::Emitter::emit_to(&app, MAIN, "career", ());
    Ok(Some(added))
}

/// Grava as configurações depois de mudar um campo que só o backend muda.
async fn change_settings(
    shared: &Shared,
    f: impl FnOnce(&mut Settings),
) -> Result<Settings, String> {
    let mut cur = shared.settings.lock().await;
    f(&mut cur);
    cur.save(&shared.settings_path).map_err(|e| e.to_string())?;
    Ok(cur.clone())
}

/// Escolhe a pasta sincronizada (o diálogo abre no OneDrive, se houver) e faz a primeira rodada.
/// `None` = cancelou.
#[tauri::command]
async fn backup_choose_folder(
    app: AppHandle,
    shared: State<'_, Arc<Shared>>,
) -> Result<Option<Settings>, String> {
    let mut dialog = backup_dialog(&app);
    if let Some(dir) = backup::suggested_folder() {
        dialog = dialog.set_directory(dir);
    }
    let picked = tauri::async_runtime::spawn_blocking(move || dialog.blocking_pick_folder())
        .await
        .map_err(|e| e.to_string())?;
    let Some(dir) = picked.and_then(|p| p.into_path().ok()) else {
        return Ok(None);
    };
    let dir = dir.to_string_lossy().into_owned();
    let settings = change_settings(&shared, |s| s.backup_dir = dir).await?;
    let shared = shared.inner().clone();
    backup::sync(&app, &shared, true).await;
    Ok(Some(settings))
}

/// Para de usar a pasta sincronizada (os arquivos ficam lá).
#[tauri::command]
async fn backup_clear_folder(shared: State<'_, Arc<Shared>>) -> Result<Settings, String> {
    change_settings(&shared, |s| s.backup_dir.clear()).await
}

/// Apaga a cópia da nuvem e a chave da conta, e desliga a opção.
#[tauri::command]
async fn backup_forget_cloud(
    app: AppHandle,
    shared: State<'_, Arc<Shared>>,
) -> Result<Settings, String> {
    backup::forget_cloud(&shared).await.map_err(backup_error)?;
    let settings = change_settings(&shared, |s| s.cloud_backup = false).await?;
    let _ = tauri::Emitter::emit_to(&app, MAIN, "backup", ());
    Ok(settings)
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
            create_tray(app.handle())?;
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
            backup_status,
            backup_now,
            backup_export,
            backup_import,
            backup_choose_folder,
            backup_clear_folder,
            backup_forget_cloud,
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

/// Um comando de diagnóstico da linha de comando (`cargo run -- --x …`, lista no CLAUDE.md).
#[derive(Debug, PartialEq)]
enum Cli {
    Diag,
    Lola {
        slug: String,
        lane: Option<String>,
        vs: Option<String>,
    },
    Api(Vec<String>),
    ReadScreen {
        alias: String,
        file: Option<String>,
    },
    Cards {
        alias: String,
        items: Vec<i64>,
    },
    /// `--picks jungle [inimigo,…] [aliado:lane,…]`
    Picks {
        lane: String,
        enemies: Vec<String>,
        allies: Vec<String>,
    },
    Mastery,
    Profile,
    Match(Option<i64>),
    Progress,
    /// `--plano [rota] [campeão]`: rota em `LANES` (outra coisa = a mais jogada), campeão pelo id.
    Plan {
        lane: Option<String>,
        champion: i64,
    },
    Scout {
        opgg: bool,
    },
    /// Campeão do OP.GG; -1 = o elo.
    Opgg(i64),
    Tiers {
        lane: String,
        tier: String,
    },
    Versus {
        slug: String,
        lane: String,
        tier: String,
    },
    Hud,
    Live,
    Record(Option<std::path::PathBuf>),
    /// `file` vazio: mostra o uso.
    Replay {
        file: Option<String>,
        alias: Option<String>,
        path: Vec<i64>,
    },
}

/// Ids separados por vírgula ("3068,3075"); o que não for número fica de fora.
fn id_list(s: Option<&String>) -> Vec<i64> {
    s.map(|s| s.split(',').filter_map(|x| x.trim().parse().ok()).collect())
        .unwrap_or_default()
}

/// Lê os argumentos. `None` = não é comando de diagnóstico (abre o app).
fn parse_cli(args: &[String]) -> Option<Cli> {
    let arg = |i: usize, default: &str| args.get(i).cloned().unwrap_or_else(|| default.into());
    let list = |i: usize| -> Vec<String> {
        args.get(i)
            .map(|s| {
                s.split(',')
                    .filter(|x| !x.is_empty())
                    .map(String::from)
                    .collect()
            })
            .unwrap_or_default()
    };
    Some(match args.first().map(String::as_str)? {
        "--diag" => Cli::Diag,
        "--lola" => Cli::Lola {
            slug: arg(1, "chogath"),
            lane: args.get(2).cloned(),
            vs: args.get(3).cloned(),
        },
        "--api" => Cli::Api(args.iter().skip(1).map(|s| s.to_lowercase()).collect()),
        "--ler-tela" => Cli::ReadScreen {
            alias: arg(1, "Ashe"),
            file: args.get(2).cloned(),
        },
        "--cartas" => Cli::Cards {
            alias: arg(1, "Ashe"),
            items: id_list(args.get(2)),
        },
        "--picks" => Cli::Picks {
            lane: arg(1, "jungle"),
            enemies: list(2),
            allies: list(3),
        },
        "--maestria" => Cli::Mastery,
        "--perfil" => Cli::Profile,
        "--partida" => Cli::Match(args.get(1).and_then(|s| s.parse().ok())),
        "--progresso" => Cli::Progress,
        "--plano" => Cli::Plan {
            lane: args
                .get(1)
                .filter(|l| scout::LANES.contains(&l.as_str()))
                .cloned(),
            champion: args.get(2).and_then(|c| c.parse().ok()).unwrap_or(0),
        },
        "--scout" => Cli::Scout {
            opgg: args.get(1).is_some_and(|a| a == "opgg"),
        },
        "--opgg" => Cli::Opgg(match args.get(1).map(String::as_str) {
            Some("elo") => -1,
            a => a.and_then(|a| a.parse().ok()).unwrap_or(0),
        }),
        "--tiers" => Cli::Tiers {
            lane: arg(1, "jungle"),
            tier: args
                .get(2)
                .cloned()
                .unwrap_or_else(|| Settings::default().tier),
        },
        "--versus" => Cli::Versus {
            slug: arg(1, "chogath"),
            lane: arg(2, "jungle"),
            tier: arg(3, "platinum"),
        },
        "--hud" => Cli::Hud,
        "--live" => Cli::Live,
        "--gravar" => Cli::Record(args.get(1).map(std::path::PathBuf::from)),
        "--replay" => Cli::Replay {
            file: args.get(1).cloned(),
            alias: args.get(2).cloned().filter(|a| !a.is_empty()),
            path: id_list(args.get(3)),
        },
        _ => return None,
    })
}

/// Comandos de diagnóstico (`cargo run -- --diag` etc.). `false` = não era um: abre o app.
pub fn cli(args: &[String]) -> bool {
    let Some(cmd) = parse_cli(args) else {
        return false;
    };
    use tauri::async_runtime::block_on;
    match cmd {
        Cli::Diag => block_on(diag()),
        Cli::Lola { slug, lane, vs } => block_on(lola_cli(slug, lane, vs)),
        Cli::Api(filters) => block_on(api_cli(&filters)),
        Cli::ReadScreen { alias, file } => block_on(offer_cli(alias, file)),
        Cli::Cards { alias, items } => block_on(cards_cli(alias, items)),
        Cli::Picks {
            lane,
            enemies,
            allies,
        } => block_on(picks_cli(lane, enemies, allies)),
        Cli::Mastery => block_on(mastery_cli()),
        Cli::Profile => block_on(career::cli(None, true)),
        Cli::Match(id) => block_on(career::cli(id, false)),
        Cli::Progress => block_on(career::progress_cli()),
        Cli::Plan { lane, champion } => career::plan_cli(lane, champion),
        Cli::Scout { opgg } => block_on(scout::diag(opgg)),
        Cli::Opgg(champion) => block_on(opgg::diag(champion)),
        Cli::Tiers { lane, tier } => block_on(tiers::cli(lane, tier)),
        Cli::Versus { slug, lane, tier } => block_on(versus::cli(slug, lane, tier)),
        Cli::Hud => hud_cli(),
        Cli::Live => block_on(live::diag()),
        Cli::Record(out) => block_on(replay::record(out)),
        Cli::Replay { file: None, .. } => {
            println!("uso: --replay <partida.jsonl> [campeão] [item,item,…]");
        }
        Cli::Replay {
            file: Some(file),
            alias,
            path,
        } => replay::replay(std::path::Path::new(&file), alias.as_deref(), &path),
    }
    true
}

/// Configuração do HUD do jogo e onde o overlay desenharia (só leitura de arquivo).
fn hud_cli() {
    let Some(path) = lcu::game_cfg_path() else {
        println!("game.cfg: não encontrado (instalação do League não achada)");
        return;
    };
    println!("game.cfg: {}", path.display());
    let Ok(text) = std::fs::read_to_string(&path) else {
        println!("game.cfg: não deu para ler");
        return;
    };
    // Só as seções que importam para o overlay (o arquivo não tem nada de outros jogadores).
    let mut section = String::new();
    for line in text.lines() {
        let l = line.trim();
        if let Some(s) = l.strip_prefix('[').and_then(|x| x.strip_suffix(']')) {
            section = s.to_ascii_lowercase();
        }
        if section == "hud" || section == "general" {
            println!("  {l}");
        }
    }
    let cfg = hud::parse_game_cfg(&text);
    println!("lido: {cfg:?}");
    let (w, h) = (
        f64::from(cfg.width.unwrap_or(1920)),
        f64::from(cfg.height.unwrap_or(1080)),
    );
    println!("escala ({w}×{h}): {:.4}", hud::ui_scale(w, h));
    println!("minimapa: {:?}", hud::minimap(w, h, &cfg.hud));
    println!("placar: {:?}", hud::scoreboard(w, h));
    for row in 0..5 {
        println!("linha {row}: {:?}", hud::scoreboard_row_center(row, w, h));
    }
}

async fn diag() {
    let Some(creds) = lcu::discover() else {
        println!("cliente: fechado (lockfile não encontrado)");
        return;
    };
    println!("cliente: porta {}", creds.port);
    let Ok(client) = lcu::Lcu::new(&creds) else {
        return;
    };
    // Arte do campeão no topo do fim de partida (Cho'Gath).
    if let Ok(c) = client
        .get("/lol-game-data/assets/v1/champions/31.json")
        .await
    {
        match assets::splash_path(&c) {
            Some(p) => match client.get_bytes(p).await {
                Ok((b, kind)) => println!("arte: {} bytes ({kind})", b.len()),
                Err(e) => println!("arte: erro {e}"),
            },
            None => println!("arte: sem caminho"),
        }
    }
    match client.get("/lol-gameflow/v1/gameflow-phase").await {
        Ok(p) => println!("fase: {p}"),
        Err(e) => println!("fase: erro {e}"),
    }
    // Idioma do cliente (o app usa `locale`; os outros campos só para conferir o formato).
    match client.get("/riotclient/region-locale").await {
        Ok(v) => println!(
            "idioma: {v} → {}",
            v.get("locale")
                .and_then(|l| l.as_str())
                .and_then(i18n::from_tag)
                .unwrap_or("(não reconhecido)")
        ),
        Err(e) => println!("idioma: erro {e}"),
    }
    // Opção "mostrar todos os timers no minimapa" do jogo (`game_settings.rs`): só esta chave.
    match client.get(game_settings::PATH).await {
        Ok(v) => println!(
            "timers no minimapa: {:?} → {:?}",
            v.pointer("/HUD/MinimapEnableAllTimers"),
            game_settings::parse(&v)
        ),
        Err(e) => println!("timers no minimapa: erro {e}"),
    }
    match client.get("/lol-perks/v1/inventory").await {
        Ok(v) => println!("runas: {v}"),
        Err(e) => println!("runas: erro {e}"),
    }
    // Modo da sala: só os campos que o app usa (a sessão traz os jogadores).
    match client.get("/lol-gameflow/v1/session").await {
        Ok(gs) => println!(
            "modo: {:?} (fila {:?}, gameMode {:?}, mapa {:?})",
            mode::Mode::from_session(&gs),
            gs.pointer("/gameData/queue/id"),
            gs.pointer("/gameData/queue/gameMode"),
            gs.pointer("/map/id")
        ),
        Err(_) => println!("modo: sem sala aberta"),
    }
    match client.get("/lol-champ-select/v1/session").await {
        Ok(s) => println!(
            "seleção: {:?}; banco: {:?}",
            champselect::parse(&s),
            champselect::parse_draft(&s).map(|d| d.bench)
        ),
        Err(_) => println!("seleção: fora da seleção de campeões"),
    }
    // ARAM: campeões oferecidos antes de você escolher (só ids).
    if let Ok(v) = client
        .get("/lol-lobby-team-builder/champ-select/v1/subset-champion-list")
        .await
    {
        println!("oferecidos: {:?}", champselect::champion_ids(&v));
    }
    match assets::Assets::load(&client).await {
        Ok(a) => println!(
            "assets: {} campeões, {} itens, {} runas, {} árvores, {} feitiços, {} cartas do Desordem",
            a.champions.len(),
            a.items.len(),
            a.perks.len(),
            a.styles.len(),
            a.spells.len(),
            a.augments.len()
        ),
        Err(e) => println!("assets: erro {e}"),
    }
}

async fn lola_cli(slug: String, lane: Option<String>, vs: Option<String>) {
    let s = Settings::default();
    let aram = lane.as_deref() == Some("aram");
    let mut q = lola::Query {
        slug,
        vs_lane: vs.as_ref().and(lane.clone()),
        lane,
        tier: s.tier,
        region: s.region,
        vs,
        ..Default::default()
    };
    if aram {
        q = q.into_aram();
    }
    let client = lola::Lolalytics::new(std::env::temp_dir().join("lobby-companion-cli"));
    match client
        .get(&q)
        .await
        .and_then(|f| lola::model::parse_build_full(&f.data))
    {
        Err(e) => println!("erro: {e}"),
        Ok(mut b) => {
            let assets = cli_assets().await;
            b.fit_cores(&assets);
            println!(
                "{} {} patch {}: WR {:.2}% PR {:.2}% ({} partidas)",
                q.slug, b.lane, b.patch, b.wr, b.pr, b.n
            );
            if let Some(r) = &b.runes_pick {
                println!(
                    "runas (mais jogada): {:?} WR {:.2}%",
                    r.selected_perk_ids(),
                    r.wr
                );
            }
            println!("feitiços: {:?}", b.spells.first().map(|c| &c.ids));
            println!("skills: {:?}", b.skill_order);
            for (i, slot) in b.slots.iter().enumerate() {
                let top: Vec<String> = slot
                    .iter()
                    .take(3)
                    .map(|x| format!("{} {:.1}% ({})", x.id, x.wr, x.n))
                    .collect();
                println!("{}º item: {}", i + 1, top.join(" | "));
            }
            // Núcleos como builds (a escolha da janela): estilo, o que combina e o que sai.
            for (c, f) in b.core.iter().zip(&b.core_fit).take(5) {
                println!(
                    "núcleo {} ({:?}) WR {:.1}% ({}): combina {:?}, de outra build {:?}",
                    c.ids.join(" › "),
                    f.style,
                    c.wr,
                    c.n,
                    f.fit,
                    f.off
                );
            }
            if let Some(v) = &b.vs {
                println!(
                    "confronto: contra o campeão {} ({}), WR geral {:.2}%; corte de itens {}",
                    v.champion_id,
                    v.lane,
                    v.usual_wr,
                    b.min_games(s.min_games)
                );
            } else {
                let me = champselect::Ally {
                    champion_id: 0,
                    lane: Some(b.lane.clone()),
                    me: true,
                };
                let metric = metric::Metric::from_setting(&s.metric);
                let team = bans::suggest(&[(me.clone(), &b)], &[], 5, metric);
                let in_team: Vec<i64> = team.iter().map(|p| p.champion_id).collect();
                let lane = bans::lane_suggest(&me, &b, &[], &in_team, 5, metric);
                for (kind, list) in [("ban (time)", team), ("ban (lane)", lane)] {
                    for p in list {
                        let r = p.reasons.first();
                        println!(
                            "{kind} ({metric:?}): campeão {} +{:.2} pts ({})",
                            p.champion_id,
                            p.gain,
                            r.map(|r| format!("{:.1}% em {} partidas, {}", r.wr, r.n, r.lane))
                                .unwrap_or_default()
                        );
                    }
                }
            }
            println!("página: {}", q.page_url());
        }
    }
}

/// `--api augment kiwi …`: funções e eventos do cliente (`GET /help`) com algum desses trechos no
/// nome ou na descrição. Só a lista do que existe; nada é chamado.
async fn api_cli(filters: &[String]) {
    let Some(creds) = lcu::discover() else {
        println!("cliente: fechado (lockfile não encontrado)");
        return;
    };
    let Ok(client) = lcu::Lcu::new(&creds) else {
        return;
    };
    let help = match client.get("/help?format=Full").await {
        Ok(v) => v,
        Err(e) => {
            println!("erro: {e}");
            return;
        }
    };
    for kind in ["functions", "events", "types"] {
        let list = help.get(kind).and_then(|v| v.as_array());
        let list = list.map_or(&[][..], Vec::as_slice);
        println!("{kind}: {} no total", list.len());
        for item in list {
            let text = item.to_string().to_lowercase();
            if filters.iter().any(|f| text.contains(f.as_str())) {
                let name = item.get("name").and_then(|n| n.as_str()).unwrap_or("?");
                let about = item.get("description").and_then(|n| n.as_str());
                println!("  {name}: {}", about.unwrap_or(""));
            }
        }
    }
}

/// `--cartas Ashe [item,item,…]`: cartas do ARAM: Desordem para o campeão (alias do cliente), pela
/// build se vierem itens. Nomes e ícones da
/// cópia dos dados do cliente; sem ela, os da base e sem a afinidade de classe.
async fn cards_cli(alias: String, items: Vec<i64>) {
    let (champ, assets) = cli_champion(alias).await;
    println!(
        "{} {:?}; {} cartas no cliente",
        champ.name,
        champ.roles,
        assets.augments.len()
    );
    let client = mayhem::Mayhem::new(std::env::temp_dir().join("lobby-companion-cli"));
    match client.get().await {
        Err(e) => println!("erro: {e}"),
        Ok(data) => {
            let build = fit::Profile::of_path(&items, &assets);
            let lang = i18n::Lang { locale: "pt_BR" };
            let c = data.rank(&champ, &assets, lang, build.as_ref());
            println!("patch {} ({}), build {:?}", c.patch, c.date, c.style);
            for (label, list) in [
                ("prismática", &c.prismatic),
                ("ouro", &c.gold),
                ("prata", &c.silver),
                ("evite", &c.avoid),
            ] {
                for x in list {
                    let off = if x.off { ", fora da build" } else { "" };
                    println!(
                        "{label}: {} ({:.1}%, {:?}{off})",
                        x.name, x.pick_rate, x.tag
                    );
                }
            }
            for l in &c.combos {
                let names: Vec<&str> = l.cards.iter().map(|x| x.name.as_str()).collect();
                println!(
                    "combo{}: {}",
                    if l.strong { " forte" } else { "" },
                    names.join(" + ")
                );
            }
        }
    }
}

/// `--ler-tela Lillia [print.png]`: lê os nomes das cartas oferecidas (do jogo aberto, ou de um
/// print da tela inteira) e mostra o que reconheceu. Nada é gravado.
#[cfg(windows)]
async fn offer_cli(alias: String, file: Option<String>) {
    let (champ, assets) = cli_champion(alias).await;
    let client = mayhem::Mayhem::new(std::env::temp_dir().join("lobby-companion-cli"));
    let data = match client.get().await {
        Ok(d) => d,
        Err(e) => return println!("erro: {e}"),
    };
    let lang = i18n::Lang { locale: "pt_BR" };
    let cards = data.rank(&champ, &assets, lang, None);
    let Some(engine) = offer::win::engine(lang.locale) else {
        return println!("sem leitor de texto no Windows");
    };
    let start = std::time::Instant::now();
    let (w, h, words) = match file {
        Some(path) => match offer::win::read_file(&engine, &path) {
            Ok(r) => r,
            Err(e) => return println!("print: {e}"),
        },
        None => match overlay::read_game_band(&engine) {
            Some(r) => r,
            None => return println!("jogo não achado (ou a tela não pôde ser copiada)"),
        },
    };
    println!(
        "{w}x{h}, faixa {:?}, {:?}",
        offer::band(w, h),
        start.elapsed()
    );
    for x in &words {
        println!("  lido: {:?} em x {:.0}", x.text, x.x);
    }
    for o in offer::offered(words, &cards.ranked, w, h) {
        println!("{:?}º {} ({:?}) em x {:.0}", o.place, o.name, o.tag, o.x);
    }
}

#[cfg(not(windows))]
async fn offer_cli(_alias: String, _file: Option<String>) {
    println!("só no Windows");
}

/// Dados do cliente (aberto, ou a cópia da última conexão) para os comandos de terminal.
async fn cli_assets() -> assets::Assets {
    let dir = std::env::var_os("LOCALAPPDATA")
        .map(|d| std::path::PathBuf::from(d).join("dev.nickmaglowsch.lobbycompanion"))
        .unwrap_or_default();
    let mut assets = assets::Assets::load_cached(&dir.join("assets.json")).unwrap_or_default();
    if let Some(creds) = lcu::discover()
        && let Ok(client) = lcu::Lcu::new(&creds)
        && let Ok(a) = assets::Assets::load(&client).await
    {
        assets = a;
    }
    assets
}

/// Campeão pelo alias e os dados do cliente (aberto, ou a cópia da última conexão).
async fn cli_champion(alias: String) -> (assets::Champion, assets::Assets) {
    let assets = cli_assets().await;
    let champ = assets
        .champions
        .values()
        .find(|c| c.alias.eq_ignore_ascii_case(&alias))
        .cloned()
        .unwrap_or_else(|| assets::Champion {
            id: 0,
            name: alias.clone(),
            alias,
            roles: Vec::new(),
        });
    (champ, assets)
}

/// Formato da maestria no cliente (só GET): quantos campeões, os campos e os 5 com mais pontos.
/// Não imprime o `puuid` (é o seu, mas não precisa aparecer).
async fn mastery_cli() {
    let Some(client) = lcu::discover().and_then(|c| lcu::Lcu::new(&c).ok()) else {
        println!("cliente: fechado (lockfile não encontrado)");
        return;
    };
    match client
        .get("/lol-champion-mastery/v1/local-player/champion-mastery")
        .await
    {
        Err(e) => println!("maestria: erro {e}"),
        Ok(v) => {
            let kind = if v.is_array() { "lista" } else { "objeto" };
            let first = v
                .as_array()
                .and_then(|a| a.first())
                .or_else(|| v.pointer("/masteries/0"));
            let mut keys: Vec<&String> = first
                .and_then(|f| f.as_object())
                .map(|o| o.keys().collect())
                .unwrap_or_default();
            keys.sort();
            let m = lola::extra::parse_mastery(&v);
            println!(
                "maestria: {kind} com {} campeões; campos: {keys:?}",
                m.len()
            );
            println!("5 com mais pontos (id, pontos): {:?}", &m[..m.len().min(5)]);
        }
    }
}

/// Sugestão de pick com dados reais, sem o cliente: candidatos da tier list, inimigos e aliados
/// por slug (`aliado:lane`). Cada inimigo/aliado custa uma requisição (cache em
/// `%TEMP%\lobby-companion-cli`). Sem `lane`, o lolalytics usa a lane mais jogada do inimigo.
async fn picks_cli(lane: String, enemies: Vec<String>, allies: Vec<String>) {
    use lola::extra;
    use lola::{Ep, Query};
    let s = Settings::default();
    let q = |ep: Ep, slug: &str, lane: Option<String>, vs_lane: Option<String>| Query {
        ep,
        slug: slug.to_string(),
        lane,
        vs_lane,
        tier: s.tier.clone(),
        region: s.region.clone(),
        ..Default::default()
    };
    let client = lola::Lolalytics::new(std::env::temp_dir().join("lobby-companion-cli"));
    let list = match client
        .get(&q(Ep::List, "", Some(lane.clone()), None))
        .await
        .and_then(|f| extra::parse_list(&f.data))
    {
        Ok(l) => l,
        Err(e) => return println!("tier list: erro {e}"),
    };
    println!(
        "tier list {}: {} campeões, média {:.2}%",
        list.lane,
        list.entries.len(),
        list.avg_wr
    );
    let mut counters = Vec::new();
    for e in &enemies {
        let r = client
            .get(&q(Ep::Counter, e, None, Some(lane.clone())))
            .await
            .and_then(|f| extra::parse_counter(&f.data));
        match r {
            Ok(c) => {
                println!(
                    "inimigo {e} (#{}) {}: WR {:.2}%, {} oponentes na lane {}",
                    c.champion_id,
                    c.lane,
                    c.wr,
                    c.rows.len(),
                    c.vs_lane
                );
                counters.push(c);
            }
            Err(err) => println!("inimigo {e}: erro {err}"),
        }
    }
    let mut teams = Vec::new();
    for a in &allies {
        let (slug, a_lane) = a.split_once(':').unwrap_or((a.as_str(), "middle"));
        let r = client
            .get(&q(Ep::BuildTeam, slug, Some(a_lane.to_string()), None))
            .await
            .and_then(|f| extra::parse_build_team(&f.data));
        match r {
            Ok(t) => {
                println!("aliado {slug} ({a_lane}): {} lanes", t.lanes.len());
                teams.push((a_lane.to_string(), t));
            }
            Err(err) => println!("aliado {slug}: erro {err}"),
        }
    }
    let enemy_inputs: Vec<picks::Enemy> = counters
        .iter()
        .map(|c| picks::Enemy {
            champion_id: c.champion_id,
            lane: c.lane.clone(),
            counters: c,
        })
        .collect();
    let mate_inputs: Vec<picks::Mate> = teams
        .iter()
        .enumerate()
        .map(|(i, (l, t))| picks::Mate {
            champion_id: -(i as i64) - 1,
            lane: l.clone(),
            team: t,
        })
        .collect();
    let candidates = picks::pool_from_tier(&list, &[], picks::POOL_SIZE);
    for metric in [metric::Metric::Wr, metric::Metric::Wpa] {
        for p in picks::suggest(
            &lane,
            &list,
            &candidates,
            &enemy_inputs,
            &mate_inputs,
            &[],
            5,
            metric,
        ) {
            let parts: Vec<String> = p
                .parts
                .iter()
                .map(|x| {
                    format!(
                        "{:+.2} {:?} #{} ({}, WR {:.1}%, {} partidas)",
                        x.delta, x.kind, x.champion_id, x.lane, x.wr, x.n
                    )
                })
                .collect();
            println!(
                "pick ({metric:?}) #{}: {:+.2} (base {:+.2}, WR {:.2}% em {}) {}",
                p.champion_id,
                p.total,
                p.base,
                p.wr,
                p.games,
                parts.join(" | ")
            );
        }
        for b in picks::tier_bans(&list, &[], 5, metric) {
            let t = b.tier.as_ref();
            println!(
                "ban pela tier list ({metric:?}): #{} +{:.3} (WR {:.2}%, PR {:.2}%, BR {:.2}%)",
                b.champion_id,
                b.gain,
                t.map(|t| t.wr).unwrap_or(0.0),
                t.map(|t| t.pr).unwrap_or(0.0),
                t.map(|t| t.br).unwrap_or(0.0)
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_from_the_window_keep_what_the_backend_owns() {
        let mut cur = Settings {
            client_locale: "pt_BR".into(),
            theme: "neon".into(),
            theme_size: Some((800.0, 700.0)),
            ..Settings::default()
        };
        cur.overlay.cs_pos = Some((0.1, 0.2));
        cur.overlay.trinket_pos = Some((0.3, 0.4));
        cur.overlay.sizes.insert("cs".into(), 1.5);
        // A cópia da janela é velha nesses campos (outra janela mudou depois).
        let mut new = Settings {
            client_locale: "en_US".into(),
            theme: String::new(),
            ..cur.clone()
        };
        new.overlay.cs_pos = None;
        new.overlay.trinket_pos = None;
        new.overlay.sizes.clear();
        new.overlay.volume = 250;
        let changed = keep_backend_fields(&cur, &mut new);
        assert_eq!(changed, SettingsChange::default(), "nada que refazer");
        assert_eq!(new.client_locale, "pt_BR");
        assert_eq!(new.theme, "neon");
        assert_eq!(new.theme_size, Some((800.0, 700.0)));
        assert_eq!(new.overlay.cs_pos, Some((0.1, 0.2)));
        assert_eq!(new.overlay.trinket_pos, Some((0.3, 0.4)));
        assert_eq!(new.overlay.sizes.get("cs"), Some(&1.5));
        assert_eq!(new.overlay.volume, 100);
    }

    #[test]
    fn settings_changes_say_what_to_redo() {
        let cur = Settings::default();
        let change = |f: fn(&mut Settings)| {
            let mut new = cur.clone();
            f(&mut new);
            keep_backend_fields(&cur, &mut new)
        };
        assert_eq!(
            change(|s| s.tier = "diamond".into()),
            SettingsChange {
                filters: true,
                ..Default::default()
            }
        );
        assert!(change(|s| s.patch = "16.1".into()).filters);
        assert!(change(|s| s.region = "br".into()).filters);
        assert_eq!(
            change(|s| s.rune_choice = "win".into()),
            SettingsChange {
                runes: true,
                ..Default::default()
            }
        );
        assert_eq!(
            change(|s| s.min_games += 1),
            SettingsChange {
                items: true,
                ..Default::default()
            }
        );
        // A métrica muda os ganhos de itens, bans e picks.
        let metric = if cur.metric == "wpa" { "wr" } else { "wpa" };
        let mut new = cur.clone();
        new.metric = metric.into();
        assert_eq!(
            keep_backend_fields(&cur, &mut new),
            SettingsChange {
                items: true,
                bans: true,
                picks: true,
                ..Default::default()
            }
        );
        assert!(change(|s| s.suggest_bans = !s.suggest_bans).bans);
        assert!(change(|s| s.suggest_picks = !s.suggest_picks).picks);
        assert!(change(|s| s.pick_pool = "outro".into()).picks);
    }

    #[test]
    fn every_overlay_widget_has_a_position_and_a_size() {
        let mut s = Settings::default();
        for w in settings::OVERLAY_WIDGETS {
            set_overlay_pos(&mut s, w, 0.5, 0.5).unwrap_or_else(|e| panic!("{w}: {e}"));
            set_overlay_size(&mut s, w, 1.2).unwrap_or_else(|e| panic!("{w}: {e}"));
        }
        assert_eq!(s.overlay.sizes.len(), settings::OVERLAY_WIDGETS.len());
        // A posição fica dentro da tela do jogo.
        set_overlay_pos(&mut s, "cs", -3.0, 9.0).unwrap();
        assert_eq!(s.overlay.cs_pos, Some((0.0, 1.0)));
        assert!(set_overlay_pos(&mut s, "cs", f64::NAN, 0.5).is_err());
        assert!(set_overlay_pos(&mut s, "cs", 0.5, f64::INFINITY).is_err());
        assert_eq!(s.overlay.cs_pos, Some((0.0, 1.0)), "nada muda no erro");
        assert!(set_overlay_pos(&mut s, "chat", 0.5, 0.5).is_err());
        // Tamanho: limitado; 1 volta ao padrão e sai do arquivo.
        set_overlay_size(&mut s, "item", 9.0).unwrap();
        assert_eq!(s.overlay.sizes.get("item"), Some(&2.5));
        set_overlay_size(&mut s, "item", 1.0).unwrap();
        assert!(!s.overlay.sizes.contains_key("item"));
        assert!(set_overlay_size(&mut s, "item", f64::NAN).is_err());
        assert!(set_overlay_size(&mut s, "chat", 1.2).is_err());
        // O arquivo continua abrindo depois de tudo isso.
        let text = serde_json::to_string(&s).unwrap();
        let back: Settings = serde_json::from_str(&text).unwrap();
        assert_eq!(back.overlay.cs_pos, s.overlay.cs_pos);
    }

    #[test]
    fn diagnostics_read_their_arguments() {
        let p = |a: &[&str]| parse_cli(&a.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(p(&[]), None);
        assert_eq!(p(&["--qualquer"]), None, "abre o app");
        assert_eq!(p(&["--diag"]), Some(Cli::Diag));
        assert_eq!(
            p(&["--lola"]),
            Some(Cli::Lola {
                slug: "chogath".into(),
                lane: None,
                vs: None
            })
        );
        assert_eq!(
            p(&["--lola", "lux", "middle", "viego"]),
            Some(Cli::Lola {
                slug: "lux".into(),
                lane: Some("middle".into()),
                vs: Some("viego".into())
            })
        );
        assert_eq!(
            p(&["--api", "Augment", "KIWI"]),
            Some(Cli::Api(vec!["augment".into(), "kiwi".into()]))
        );
        assert_eq!(
            p(&["--cartas", "Jinx", "3031, x,3006"]),
            Some(Cli::Cards {
                alias: "Jinx".into(),
                items: vec![3031, 3006]
            })
        );
        assert_eq!(
            p(&["--picks", "jungle", "viego,,lux", "ahri:middle"]),
            Some(Cli::Picks {
                lane: "jungle".into(),
                enemies: vec!["viego".into(), "lux".into()],
                allies: vec!["ahri:middle".into()]
            })
        );
        assert_eq!(p(&["--partida", "123"]), Some(Cli::Match(Some(123))));
        assert_eq!(p(&["--partida", "x"]), Some(Cli::Match(None)));
        assert_eq!(p(&["--scout", "opgg"]), Some(Cli::Scout { opgg: true }));
        assert_eq!(p(&["--scout"]), Some(Cli::Scout { opgg: false }));
        assert_eq!(p(&["--opgg", "elo"]), Some(Cli::Opgg(-1)));
        assert_eq!(p(&["--opgg", "31"]), Some(Cli::Opgg(31)));
        assert_eq!(p(&["--opgg"]), Some(Cli::Opgg(0)));
        assert_eq!(
            p(&["--tiers", "aram"]),
            Some(Cli::Tiers {
                lane: "aram".into(),
                tier: Settings::default().tier
            })
        );
        assert_eq!(
            p(&["--versus"]),
            Some(Cli::Versus {
                slug: "chogath".into(),
                lane: "jungle".into(),
                tier: "platinum".into()
            })
        );
        assert_eq!(p(&["--gravar"]), Some(Cli::Record(None)));
        assert_eq!(
            p(&["--plano", "jungle", "64"]),
            Some(Cli::Plan {
                lane: Some("jungle".into()),
                champion: 64
            })
        );
        assert_eq!(
            p(&["--plano", "selva"]),
            Some(Cli::Plan {
                lane: None,
                champion: 0
            })
        );
        assert_eq!(
            p(&["--replay"]),
            Some(Cli::Replay {
                file: None,
                alias: None,
                path: vec![]
            })
        );
        assert_eq!(
            p(&["--replay", "a.jsonl", "", "3068,3075"]),
            Some(Cli::Replay {
                file: Some("a.jsonl".into()),
                alias: None,
                path: vec![3068, 3075]
            })
        );
        for flag in [
            "--maestria",
            "--perfil",
            "--progresso",
            "--hud",
            "--live",
            "--ler-tela",
        ] {
            assert!(p(&[flag]).is_some(), "{flag}");
        }
    }
}
