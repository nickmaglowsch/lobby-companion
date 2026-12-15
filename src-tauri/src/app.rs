//! Estado do app e o laço principal: espera o cliente, ouve o WebSocket e reage
//! à seleção de campeões (buscar build → importar → avisar a janela).
//!
//! Concorrência: o laço do WebSocket é o único que escreve o estado da seleção ([`Selection`]);
//! buscas e contas rodam em tarefas soltas. Cada tipo de conta (build em tela, bans, picks) tem
//! um contador de geração: quem começa sobe o contador, e só a geração atual escreve no snapshot
//! (conferido com o snapshot travado, em [`snapshot::Ticket`]). Assim uma resposta atrasada nunca
//! escreve por cima de uma mais nova, nem deixa "carregando" para trás.
//!
//! Partes: [`snapshot`] (o que a janela mostra), [`worker`] (conexão e fases), [`session`] (a
//! sessão da seleção), [`build`] (build em tela), [`ban_advice`], [`pick_advice`], [`aram`] (banco e
//! cartas), [`import`] (levar para o cliente), [`icons`] e [`own_pages`] (páginas de runas próprias).

mod aram;
mod ban_advice;
mod build;
mod icons;
mod import;
mod own_pages;
mod pick_advice;
mod session;
mod snapshot;
mod worker;

pub use crate::import::{ImportReport, Outcome, Scope};
pub use aram::{cards_for, set_card_style};
pub use ban_advice::refresh_bans;
pub use build::{load_build, lookup, open_build, set_core, set_mode, set_vs};
pub use icons::fetch_icon;
pub use import::{apply_change, reimport};
pub use own_pages::{
    choose_runes, delete_own_runes, own_pages, save_own_runes, save_own_runes_page,
};
pub use pick_advice::{game_plan, my_lane, refresh_picks};
pub(crate) use snapshot::update;
pub use snapshot::{
    BanAdvice, BenchAdvice, BenchOption, CardAdvice, PickAdvice, Snapshot, SynergyAdvice,
};
pub use worker::{apply_locale, set_jungle_timers, worker};

use crate::assets::{Assets, Champion};
use crate::i18n;
use crate::import::{ban, pick};
use crate::lcu::Lcu;
use crate::lola::Lolalytics;
use crate::mayhem::Mayhem;
use crate::own_runes::OwnPages;
use crate::settings::Settings;
use session::Selection;
use snapshot::Gen;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use tokio::sync::{Mutex, RwLock};
use tokio::task::AbortHandle;

#[cfg(test)]
use {
    crate::import::may_import,
    crate::{champselect, lcu, mode::Mode, own_runes::OwnPage},
    aram::{bench_wanted, sort_bench},
    icons::{content_type, icon_file},
    import::{run_import_scoped, should_auto_apply},
    own_pages::store_own,
    serde_json::Value,
    session::{Seen, show_session},
    snapshot::{enter_champ_select, enter_game, left_session},
    std::sync::atomic::{AtomicU64, Ordering},
};

pub struct Shared {
    pub lcu: RwLock<Option<Lcu>>,
    pub assets: RwLock<Option<Arc<Assets>>>,
    pub snapshot: Mutex<Snapshot>,
    pub settings: Mutex<Settings>,
    pub settings_path: PathBuf,
    /// Layout "classic" (o tamanho da janela depende dele): cópia das configurações para abrir a
    /// janela sem esperar a trava delas.
    pub classic_layout: AtomicBool,
    /// Idem para o tamanho que o tema pede.
    pub theme_size: std::sync::Mutex<Option<(f64, f64)>>,
    pub lola: Lolalytics,
    /// Cartas do ARAM: Desordem (arammayhem.com).
    mayhem: Mayhem,
    /// Loja de temas (GitHub Pages do lobby-companion-themes).
    pub store: crate::store::Store,
    /// Ícones já servidos à janela (`fetch_icon`), até `ICON_MEMORY`.
    icons: Mutex<HashMap<String, (Vec<u8>, String)>>,
    /// `assets.json` e `icons/` (cópia do cliente para usar sem ele aberto).
    data_dir: PathBuf,
    /// Download dos ícones da janela na conexão atual (trava síncrona: nunca atravessa `.await`).
    prefetch: std::sync::Mutex<Option<AbortHandle>>,
    select: Mutex<Selection>,
    /// Geração do build em tela (`load_build`): respostas atrasadas são descartadas.
    build_gen: Gen,
    /// Uma importação por vez: cliques rápidos não podem intercalar apagar/criar página.
    import_lock: Mutex<()>,
    bans_gen: Gen,
    /// Geração da sugestão de pick e da sinergia.
    picks_gen: Gen,
    cards_gen: Gen,
    /// Busca dos times da partida (`lineup.rs`): sobe ao começar uma e ao sair da partida.
    lineup_gen: Gen,
    /// Quem o jogo mostrava na última partida, sem nomes (`Lineup::shown`): o placar do fim
    /// (`postgame.rs`) não identifica os outros.
    pub last_shown: std::sync::Mutex<Option<crate::lineup::Shown>>,
    /// Páginas de runas próprias (`rune-pages.json`, ao lado de `settings.json`).
    own_runes: Mutex<OwnPages>,
    own_runes_path: PathBuf,
    /// Idioma do sistema operacional (último recurso do idioma automático).
    system_locale: Option<String>,
    /// Estado do overlay na partida (o mesmo `Arc` fica no `manage` do Tauri).
    pub overlay: Arc<crate::overlay::OverlayState>,
    /// Elo, histórico e análises (`profile.json`, ao lado de `settings.json`).
    pub career: crate::career::Career,
    /// Cópia do histórico fora do PC (`backup.rs`).
    pub backup: crate::backup::Backup,
}

impl Shared {
    /// O cliente aberto (`None` = fechado).
    pub async fn lcu(&self) -> Option<Lcu> {
        self.lcu.read().await.clone()
    }

    /// O cliente aberto; fechado, o erro que a janela mostra.
    async fn client(&self) -> Result<Lcu, String> {
        self.lcu()
            .await
            .ok_or_else(|| crate::t!("err.clientClosed"))
    }

    /// Os dados do cliente (da conexão atual ou a cópia da última).
    pub async fn assets(&self) -> Option<Arc<Assets>> {
        self.assets.read().await.clone()
    }

    /// Um campeão dos dados do cliente.
    pub async fn champion(&self, id: i64) -> Option<Champion> {
        self.assets.read().await.as_ref()?.champion(id).cloned()
    }

    pub fn new(settings_path: PathBuf, cache_dir: PathBuf) -> Self {
        let career = crate::career::Career::new(settings_path.with_file_name("profile.json"));
        let own_runes_path = settings_path.with_file_name("rune-pages.json");
        let data_dir = cache_dir
            .parent()
            .map_or_else(|| cache_dir.clone(), PathBuf::from);
        // Sem o cliente aberto, a janela usa a cópia da última conexão (nomes, runas, árvores).
        let cached = Assets::load_cached(&data_dir.join("assets.json")).map(Arc::new);
        let settings = Settings::load(&settings_path);
        let system_locale = i18n::system_locale();
        let locale = settings.locale(system_locale.as_deref());
        i18n::set_current(locale);
        Self {
            lcu: RwLock::new(None),
            assets: RwLock::new(cached),
            snapshot: Mutex::new(Snapshot {
                phase: "None".into(),
                locale: locale.into(),
                jungle_timers: crate::game_settings::read_file(),
                ..Default::default()
            }),
            classic_layout: AtomicBool::new(settings.is_classic()),
            theme_size: std::sync::Mutex::new(settings.theme_size),
            settings: Mutex::new(settings),
            settings_path,
            lola: Lolalytics::new(cache_dir),
            mayhem: Mayhem::new(data_dir.join("mayhem")),
            store: crate::store::Store::new(data_dir.join("store")),
            icons: Mutex::new(HashMap::new()),
            data_dir,
            prefetch: std::sync::Mutex::default(),
            select: Mutex::default(),
            build_gen: Gen::default(),
            import_lock: Mutex::new(()),
            bans_gen: Gen::default(),
            picks_gen: Gen::default(),
            cards_gen: Gen::default(),
            lineup_gen: Gen::default(),
            last_shown: std::sync::Mutex::new(None),
            own_runes: Mutex::new(OwnPages::load(&own_runes_path)),
            own_runes_path,
            system_locale,
            overlay: Arc::default(),
            career,
            backup: crate::backup::Backup::default(),
        }
    }
}

/// Bane o campeão clicado na sugestão de ban, se for a sua vez (sessão lida de novo agora).
pub async fn ban_champion(shared: &Shared, champion_id: i64) -> Result<(), String> {
    let lcu = shared.client().await?;
    ban::apply(&lcu, champion_id).await
}

/// Clique numa sugestão de pick: marca o campeão no cliente, sem travar (`import::pick`).
pub async fn pick_champion(shared: &Shared, champion_id: i64) -> Result<(), String> {
    let lcu = shared.client().await?;
    pick::apply(&lcu, champion_id).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::sample_assets;
    use crate::lola::model::{parse_build_full, tests::fixture};
    use crate::testing::{FakeLcu, TempDir, block_on, shared as test_shared};
    use serde_json::json;

    /// Sessão da seleção do ponto de vista do jogador local (célula 2), com o formato do cliente.
    fn session(
        champion: i64,
        hover: i64,
        locked: bool,
        position: &str,
        spells: (i64, i64),
    ) -> Value {
        json!({
            "localPlayerCellId": 2,
            "timer": {"phase": "BAN_PICK"},
            "myTeam": [
                {"cellId": 1, "championId": 99, "assignedPosition": "top"},
                {"cellId": 2, "championId": champion, "championPickIntent": hover,
                 "assignedPosition": position, "spell1Id": spells.0, "spell2Id": spells.1}
            ],
            "theirTeam": [{"cellId": 6, "championId": 64}],
            "actions": [[{"id": 5, "actorCellId": 2, "type": "pick", "isInProgress": !locked,
                          "completed": locked, "championId": champion}]]
        })
    }

    /// O que `handle_session` vê: você, o time visível e a sua lane.
    fn observe(sel: &mut Selection, generation: &AtomicU64, s: &Value) -> Seen {
        let me = champselect::parse(s).unwrap();
        let lane = me
            .position
            .as_deref()
            .and_then(champselect::lolalytics_lane)
            .map(String::from);
        sel.observe(
            &me,
            champselect::parse_draft(s),
            lane.as_deref(),
            generation,
        )
    }

    #[test]
    fn selection_fetches_and_imports_once_per_locked_champion_and_lane() {
        let (mut sel, generation) = (Selection::default(), AtomicU64::new(0));
        // Hover: a janela mostra, mas nada é buscado nem importado.
        let hover = observe(
            &mut sel,
            &generation,
            &session(0, 31, false, "JUNGLE", (4, 11)),
        );
        assert!(hover.me_changed && hover.start.is_none());
        assert!(hover.draft_view.is_some(), "primeira sessão mostra o time");
        // Mesma sessão de novo (o timer muda a cada segundo): nada a fazer.
        let tick = observe(
            &mut sel,
            &generation,
            &session(0, 31, false, "JUNGLE", (4, 11)),
        );
        assert_eq!(tick, Seen::default());
        // Travou: busca uma vez.
        let lock = observe(
            &mut sel,
            &generation,
            &session(31, 0, true, "JUNGLE", (4, 11)),
        );
        assert_eq!(lock.start, Some(1));
        let again = observe(
            &mut sel,
            &generation,
            &session(31, 0, true, "JUNGLE", (4, 11)),
        );
        assert_eq!(again, Seen::default());
        // Trocou um feitiço depois de travar: você mudou, mas o build é o mesmo.
        let spell = observe(
            &mut sel,
            &generation,
            &session(31, 0, true, "JUNGLE", (4, 12)),
        );
        assert!(spell.me_changed && spell.start.is_none());
        // Trocou de lane (troca de posição no cliente): busca de novo.
        let lane = observe(
            &mut sel,
            &generation,
            &session(31, 0, true, "MIDDLE", (4, 12)),
        );
        assert_eq!(lane.start, Some(2));
        assert!(
            lane.draft_view.is_some(),
            "a lane mudou: bans e picks refazem"
        );
        // Trocou de campeão (troca com aliado): busca de novo.
        let swap = observe(
            &mut sel,
            &generation,
            &session(62, 0, true, "MIDDLE", (4, 12)),
        );
        assert_eq!(swap.start, Some(3));
        // A sessão acabou e outra começou: o mesmo campeão importa de novo.
        sel.forget_session();
        let next = observe(
            &mut sel,
            &generation,
            &session(62, 0, true, "MIDDLE", (4, 12)),
        );
        assert_eq!(next.start, Some(4));
        assert_eq!(generation.load(Ordering::SeqCst), 4);
    }

    #[test]
    fn session_in_the_window() {
        let mut s = Snapshot::default();
        let me = champselect::parse(&session(0, 31, false, "JUNGLE", (4, 11))).unwrap();
        let seen = Seen {
            draft_view: Some((vec![99, 0], vec![64], false)),
            me_changed: true,
            start: None,
        };
        show_session(&mut s, &me, seen, (false, true));
        assert!(s.in_champ_select && s.can_pick && !s.can_ban && !s.locked);
        // Antes de travar e sem build: a janela mostra o hover.
        assert_eq!((s.my_champion, s.champion_id), (31, 31));
        assert_eq!(
            (s.ally_picks.clone(), s.enemy_picks.clone()),
            (vec![99, 0], vec![64])
        );
        // Travou e começou a busca: o campeão em tela é trocado por `load_build`, não aqui.
        let locked = champselect::parse(&session(62, 0, true, "JUNGLE", (4, 11))).unwrap();
        let seen = Seen {
            draft_view: None,
            me_changed: true,
            start: Some(1),
        };
        show_session(&mut s, &locked, seen, (false, false));
        assert!(s.locked && !s.can_pick);
        assert_eq!((s.my_champion, s.champion_id), (62, 31));
        left_session(&mut s);
        assert!(!s.in_champ_select && !s.locked && !s.can_ban && !s.can_pick);
        assert_eq!(s.my_champion, 0);
        assert!(s.ally_picks.is_empty() && s.enemy_picks.is_empty());
    }

    #[test]
    fn new_champ_select_and_game_forget_the_previous_state() {
        const GREEDY: Option<crate::review::RuleId> = Some(crate::review::RuleId::Cause(
            crate::review::DeathTag::Greedy,
        ));
        let dir = TempDir::new("phase");
        let shared = test_shared(&dir, |_| {});
        let mut s = Snapshot {
            loading: true,
            locked: true,
            post_game: 77,
            error: Some("x".into()),
            warning: Some("y".into()),
            import: Some(ImportReport::default()),
            vs_champion_id: 64,
            vs_lane: Some("top".into()),
            enemy_picks: vec![64],
            ally_picks: vec![99],
            can_ban: true,
            can_pick: true,
            banning: true,
            ..Snapshot::default()
        };
        enter_champ_select(&mut s, &shared, "ChampSelect", true);
        assert_eq!(s.phase, "ChampSelect");
        assert!(s.in_champ_select && s.borderless_switched);
        assert!(!s.loading && !s.locked && s.post_game == 0);
        assert!(s.error.is_none() && s.warning.is_none() && s.import.is_none());
        assert_eq!((s.vs_champion_id, s.vs_lane.clone()), (0, None));
        assert!(s.enemy_picks.is_empty() && s.ally_picks.is_empty());
        assert!(s.bans.is_none() && s.picks.is_none() && s.cards.is_none() && s.bench.is_none());
        // As buscas em andamento da seleção anterior não escrevem mais.
        for g in [
            &shared.build_gen,
            &shared.bans_gen,
            &shared.picks_gen,
            &shared.cards_gen,
        ] {
            assert_eq!(g.load(Ordering::SeqCst), 1);
        }
        enter_game(&mut s, "InProgress", GREEDY);
        assert_eq!(s.phase, "InProgress");
        assert!(!s.in_champ_select && !s.banning && !s.can_ban && !s.can_pick);
        // A regra ativa vai para a tela de carregamento só no Rift; a seleção seguinte a tira.
        assert_eq!(s.live_rule, GREEDY);
        enter_champ_select(&mut s, &shared, "ChampSelect", false);
        assert_eq!(s.live_rule, None);
        s.mode = Mode::Aram;
        enter_game(&mut s, "GameStart", GREEDY);
        assert_eq!(s.live_rule, None);
    }

    /// Cliente com uma página de runas do usuário, um conjunto de itens dele e você no Cho'Gath
    /// (31) com Ignite/Smite, numa partida do Rift.
    fn client(queue: (i64, &str, i64)) -> FakeLcu {
        let fake = FakeLcu::start();
        fake.get(
            "/lol-gameflow/v1/session",
            &json!({"map": {"id": queue.2}, "gameData": {"queue": {"id": queue.0, "gameMode": queue.1, "mapId": queue.2}}}),
        )
        .get(
            "/lol-perks/v1/pages",
            &json!([{"id": 1, "name": "Minha", "current": true, "isDeletable": true}]),
        )
        .get("/lol-perks/v1/inventory", &json!({"canAddCustomPage": true}))
        .on("POST", "/lol-perks/v1/pages", 200, &json!({"id": 9}))
        .on("PUT", "/lol-perks/v1/currentpage", 200, &json!(null))
        .get("/lol-summoner/v1/current-summoner", &json!({"summonerId": 7}))
        .get(
            "/lol-item-sets/v1/item-sets/7/sets",
            &json!({"accountId": 3, "itemSets": [{"uid": "user-1", "title": "Meu conjunto"}]}),
        )
        .on("PUT", "/lol-item-sets/v1/item-sets/7/sets", 200, &json!({}))
        .get(
            "/lol-champ-select/v1/session",
            &session(31, 0, true, "JUNGLE", (14, 11)),
        )
        .on(
            "PATCH",
            "/lol-champ-select/v1/session/my-selection",
            200,
            &json!({}),
        );
        fake
    }

    /// `Shared` com o cliente, os assets e o build do Cho'Gath em tela.
    fn with_build(
        dir: &TempDir,
        fake: &FakeLcu,
        settings: impl FnOnce(&mut Settings),
    ) -> Arc<Shared> {
        let shared = test_shared(dir, settings);
        block_on(async {
            *shared.lcu.write().await = Some(fake.lcu.clone());
            *shared.assets.write().await = Some(Arc::new(sample_assets()));
            let mut s = shared.snapshot.lock().await;
            s.build = Some(Arc::new(parse_build_full(&fixture()).unwrap()));
            s.champion_id = 31;
        });
        shared
    }

    #[test]
    fn import_writes_runes_items_and_spells_and_keeps_what_is_the_users() {
        let dir = TempDir::new("import");
        let fake = client((420, "CLASSIC", 11));
        let shared = with_build(&dir, &fake, |_| {});
        let rep = block_on(run_import_scoped(&shared, Scope::ALL, |_| true))
            .unwrap()
            .unwrap();
        for (what, o) in [
            ("runas", &rep.runes),
            ("itens", &rep.items),
            ("feitiços", &rep.spells),
        ] {
            let o = o
                .as_ref()
                .unwrap_or_else(|| panic!("{what}: sem resultado"));
            assert!(o.ok, "{what}: {}", o.msg);
        }
        let writes = fake.writes();
        for w in &writes {
            assert!(
                lcu::write_allowed(&w.method, &w.path),
                "{} {}",
                w.method,
                w.path
            );
            assert!(w.body.get("completed").is_none(), "nunca trava: {w:?}");
        }
        // Página de runas nova com o nosso prefixo; a do usuário não foi apagada.
        let page = writes
            .iter()
            .find(|w| w.method == "POST" && w.path == "/lol-perks/v1/pages")
            .expect("página criada");
        assert!(
            page.body["name"]
                .as_str()
                .unwrap()
                .starts_with("LC: Cho'Gath")
        );
        assert!(!writes.iter().any(|w| w.method == "DELETE"));
        // Conjunto de itens: o do usuário fica, o nosso entra.
        let sets = writes
            .iter()
            .find(|w| w.method == "PUT" && w.path.starts_with("/lol-item-sets/"))
            .expect("conjuntos gravados");
        let uids: Vec<&str> = sets.body["itemSets"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|s| s["uid"].as_str())
            .collect();
        assert_eq!(uids[0], "user-1");
        assert!(uids[1].starts_with("lc-"), "{uids:?}");
        // Feitiços do build (Flash + Smite), com a Smite onde já estava.
        let spells = writes
            .iter()
            .find(|w| w.path == "/lol-champ-select/v1/session/my-selection")
            .expect("feitiços");
        assert_eq!(spells.body, json!({"spell1Id": 4, "spell2Id": 11}));
        // O overlay ficou com a ordem de compra do build importado.
        let (alias, path) = shared.overlay.path_of();
        assert_eq!(alias.as_deref(), Some("Chogath"));
        assert!(!path.is_empty());
    }

    #[test]
    fn import_does_nothing_when_it_no_longer_applies() {
        let dir = TempDir::new("import-skip");
        let fake = client((420, "CLASSIC", 11));
        let shared = with_build(&dir, &fake, |_| {});
        // A tela mudou de campeão antes da vez desta importação.
        assert!(
            block_on(run_import_scoped(&shared, Scope::ALL, |_| false))
                .unwrap()
                .is_none()
        );
        // Build ainda carregando.
        block_on(async { shared.snapshot.lock().await.loading = true });
        assert!(
            block_on(run_import_scoped(&shared, Scope::ALL, |_| true))
                .unwrap()
                .is_none()
        );
        assert!(fake.requests().is_empty(), "{:?}", fake.requests());
    }

    #[test]
    fn import_refuses_the_build_of_another_mode() {
        for queue in [
            (2450, "KIWI_JADE", 453),
            (450, "ARAM", 12),
            (1700, "CHERRY", 30),
        ] {
            let dir = TempDir::new("import-mode");
            let fake = client(queue);
            let shared = with_build(&dir, &fake, |_| {});
            let err = block_on(run_import_scoped(&shared, Scope::ALL, |_| true)).unwrap_err();
            assert!(!err.is_empty());
            assert!(fake.writes().is_empty(), "{queue:?}: {:?}", fake.writes());
        }
    }

    #[test]
    fn import_follows_the_scope_and_the_settings() {
        let dir = TempDir::new("import-scope");
        let fake = client((420, "CLASSIC", 11));
        let shared = with_build(&dir, &fake, |s| s.import_items = false);
        let rep = block_on(run_import_scoped(&shared, Scope::RUNES, |_| true))
            .unwrap()
            .unwrap();
        assert!(rep.runes.is_some() && rep.items.is_none() && rep.spells.is_none());
        assert!(
            fake.writes()
                .iter()
                .all(|w| w.path.starts_with("/lol-perks/"))
        );
        // Itens desligados nas configurações: nem pedindo todos.
        let rep = block_on(run_import_scoped(&shared, Scope::ALL, |_| true))
            .unwrap()
            .unwrap();
        assert!(rep.items.is_none());
        assert!(
            !fake
                .writes()
                .iter()
                .any(|w| w.path.starts_with("/lol-item-sets/"))
        );
    }

    #[test]
    fn invalid_rune_page_never_deletes_the_players_page() {
        let dir = TempDir::new("import-bad-runes");
        let fake = client((420, "CLASSIC", 11));
        // Sem espaço: com "substituir a página atual" ligado, a do usuário seria apagada.
        fake.get(
            "/lol-perks/v1/inventory",
            &json!({"canAddCustomPage": false}),
        );
        let shared = with_build(&dir, &fake, |s| {
            s.replace_current_page = true;
            s.rune_choice = "pick".into();
        });
        // Lolalytics fora de sintonia com o cliente (patch): runas fora da fileira.
        block_on(async {
            let mut s = shared.snapshot.lock().await;
            let mut b = (**s.build.as_ref().unwrap()).clone();
            let set = b.runes_pick.as_mut().unwrap();
            set.primary.swap(1, 2);
            s.build = Some(Arc::new(b));
        });
        let rep = block_on(run_import_scoped(&shared, Scope::RUNES, |_| true))
            .unwrap()
            .unwrap();
        assert!(!rep.runes.unwrap().ok);
        assert!(
            !fake.requests().iter().any(|w| w.method == "DELETE"),
            "{:?}",
            fake.requests()
        );
        assert!(fake.writes().is_empty(), "{:?}", fake.writes());
    }

    #[test]
    fn spells_only_for_your_own_champion() {
        let dir = TempDir::new("import-spells");
        let fake = client((420, "CLASSIC", 11));
        // Na seleção você está no Wukong; a tela mostra o Cho'Gath (busca).
        fake.get(
            "/lol-champ-select/v1/session",
            &session(62, 0, true, "JUNGLE", (14, 11)),
        );
        let shared = with_build(&dir, &fake, |_| {});
        let rep = block_on(run_import_scoped(&shared, Scope::ALL, |_| true))
            .unwrap()
            .unwrap();
        assert!(rep.spells.is_none());
        assert!(
            !fake
                .writes()
                .iter()
                .any(|w| w.path.contains("my-selection"))
        );
        // Fora da seleção (sem sessão): feitiços não existem.
        let fake = client((420, "CLASSIC", 11));
        fake.on("GET", "/lol-champ-select/v1/session", 404, &json!({}));
        let shared = with_build(&dir, &fake, |_| {});
        let rep = block_on(run_import_scoped(&shared, Scope::ALL, |_| true))
            .unwrap()
            .unwrap();
        assert!(rep.spells.is_none());
    }

    #[test]
    fn import_without_client_or_build_explains() {
        let dir = TempDir::new("import-none");
        let shared = test_shared(&dir, |_| {});
        // Sem build em tela.
        assert!(block_on(run_import_scoped(&shared, Scope::ALL, |_| true)).is_err());
        // Com build, sem cliente.
        block_on(async {
            shared.snapshot.lock().await.build =
                Some(Arc::new(parse_build_full(&fixture()).unwrap()));
        });
        assert!(block_on(run_import_scoped(&shared, Scope::ALL, |_| true)).is_err());
        assert!(block_on(ban_champion(&shared, 31)).is_err());
        assert!(block_on(pick_champion(&shared, 31)).is_err());
    }

    #[test]
    fn the_window_applies_only_with_the_client_and_your_champion() {
        let dir = TempDir::new("auto");
        let fake = FakeLcu::start();
        let shared = test_shared(&dir, |_| {});
        // Sem o cliente: nada vai.
        assert!(!block_on(should_auto_apply(&shared, 31)));
        block_on(async { *shared.lcu.write().await = Some(fake.lcu.clone()) });
        // No lobby, o que está na tela vai.
        assert!(block_on(should_auto_apply(&shared, 31)));
        // Na seleção, só o seu campeão.
        block_on(async {
            let mut s = shared.snapshot.lock().await;
            s.phase = "ChampSelect".into();
            s.in_champ_select = true;
            drop(s);
            let me = champselect::parse(&session(31, 0, true, "JUNGLE", (4, 11)));
            shared.select.lock().await.me = me;
        });
        assert!(block_on(should_auto_apply(&shared, 31)));
        assert!(!block_on(should_auto_apply(&shared, 62)));
        // Importação automática desligada: nada.
        block_on(async { shared.settings.lock().await.auto_import = false });
        assert!(!block_on(should_auto_apply(&shared, 31)));
    }

    #[test]
    fn pick_click_marks_without_locking_and_ban_waits_for_your_turn() {
        let dir = TempDir::new("click");
        let fake = FakeLcu::start();
        fake.get(
            "/lol-champ-select/v1/session",
            &session(0, 0, false, "JUNGLE", (4, 11)),
        )
        .on(
            "PATCH",
            "/lol-champ-select/v1/session/actions/5",
            200,
            &json!({}),
        );
        let shared = test_shared(&dir, |_| {});
        block_on(async { *shared.lcu.write().await = Some(fake.lcu.clone()) });
        block_on(pick_champion(&shared, 31)).unwrap();
        let w = fake.writes();
        assert_eq!(w.len(), 1);
        assert_eq!(w[0].path, "/lol-champ-select/v1/session/actions/5");
        assert_eq!(w[0].body["championId"], json!(31));
        assert!(w[0].body.get("completed").is_none(), "{:?}", w[0].body);
        // Não é a sua vez de banir (a sessão só tem a sua escolha): nada vai.
        assert!(block_on(ban_champion(&shared, 64)).is_err());
        assert_eq!(fake.writes().len(), 1);
    }

    #[test]
    fn own_pages_change_in_memory_only_after_the_file() {
        let dir = TempDir::new("own");
        let shared = test_shared(&dir, |_| {});
        let page = || {
            OwnPage::from_editor(
                8100,
                8200,
                vec![9923, 8126, 8140, 8106, 8224, 8234, 5008, 5010, 5011],
                0,
            )
            .unwrap()
        };
        let list = block_on(async {
            let mut pages = shared.own_runes.lock().await;
            let mut next = pages.clone();
            next.upsert(31, None, page());
            store_own(&shared, &mut pages, next)
        })
        .unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(OwnPages::load(&shared.own_runes_path).entries().len(), 1);
        // O arquivo não grava (no lugar dele, uma pasta): a memória continua como estava.
        std::fs::remove_file(&shared.own_runes_path).unwrap();
        std::fs::create_dir_all(&shared.own_runes_path).unwrap();
        let err = block_on(async {
            let mut pages = shared.own_runes.lock().await;
            let mut next = pages.clone();
            next.upsert(62, None, page());
            store_own(&shared, &mut pages, next)
        });
        assert!(err.is_err());
        assert_eq!(block_on(own_pages(&shared)).len(), 1);
    }

    #[test]
    fn icons_come_from_memory_disk_or_client_and_stay_inside_the_folder() {
        let dir = TempDir::new("icons");
        let shared = test_shared(&dir, |_| {});
        let file = icon_file(&shared, "/lol-game-data/assets/v1/x/../a b.png");
        assert!(file.starts_with(shared.data_dir.join("icons")));
        assert_eq!(file.file_name().unwrap(), "v1_x_.._a_b.png");
        assert_eq!(content_type("a.PNG"), "image/png");
        assert_eq!(content_type("a.jpeg"), "image/jpeg");
        assert_eq!(content_type("a.svg"), "image/svg+xml");
        assert_eq!(content_type("a.webp"), "image/webp");
        assert_eq!(content_type("a"), "application/octet-stream");
        // Só os assets do jogo, sem subir pastas.
        for bad in [
            "/lol-summoner/v1/current-summoner",
            "/lol-game-data/assets/../x.png",
        ] {
            assert!(block_on(fetch_icon(&shared, bad)).is_err(), "{bad}");
        }
        assert!(block_on(fetch_icon(&shared, "/splash/0")).is_err());
        // Sem o cliente: o disco serve.
        let path = "/lol-game-data/assets/v1/a.png";
        let on_disk = icon_file(&shared, path);
        std::fs::create_dir_all(on_disk.parent().unwrap()).unwrap();
        std::fs::write(&on_disk, b"disco").unwrap();
        assert_eq!(
            block_on(fetch_icon(&shared, path)).unwrap(),
            (b"disco".to_vec(), "image/png".to_string())
        );
        // Fora do disco: vem do cliente e fica guardado.
        let fake = FakeLcu::start();
        fake.get("/lol-game-data/assets/v1/b.png", &json!("cliente"));
        block_on(async { *shared.lcu.write().await = Some(fake.lcu.clone()) });
        let got = block_on(fetch_icon(&shared, "/lol-game-data/assets/v1/b.png")).unwrap();
        assert_eq!(got.0, b"\"cliente\"".to_vec());
        assert_eq!(
            std::fs::read(icon_file(&shared, "/lol-game-data/assets/v1/b.png")).unwrap(),
            got.0
        );
        // Da memória: o cliente não é chamado de novo.
        let before = fake.requests().len();
        block_on(fetch_icon(&shared, "/lol-game-data/assets/v1/b.png")).unwrap();
        assert_eq!(fake.requests().len(), before);
    }

    #[test]
    fn import_report_merge_keeps_what_was_not_touched() {
        let mut r = ImportReport {
            runes: Some(Outcome::ok("runas")),
            items: Some(Outcome::fail("itens")),
            spells: None,
        };
        r.merge(ImportReport {
            items: Some(Outcome::ok("itens de novo")),
            ..Default::default()
        });
        assert_eq!(r.runes.unwrap().msg, "runas");
        let items = r.items.unwrap();
        assert!(items.ok && items.msg == "itens de novo");
        assert!(r.spells.is_none());
        assert!(!Outcome::from(Err("x".into())).ok);
    }

    #[test]
    fn imports_only_the_build_of_the_room() {
        assert!(may_import(Some(Mode::Rift), false).is_ok());
        assert!(may_import(Some(Mode::Aram), true).is_ok());
        assert!(may_import(Some(Mode::Mayhem), true).is_ok());
        assert!(may_import(None, true).is_ok() && may_import(None, false).is_ok());
        assert_eq!(may_import(Some(Mode::Aram), false), Err("import.otherMode"));
        assert_eq!(may_import(Some(Mode::Rift), true), Err("import.otherMode"));
        for aram in [true, false] {
            assert_eq!(
                may_import(Some(Mode::Other), aram),
                Err("import.unsupportedMode")
            );
        }
    }

    #[test]
    fn bench_order() {
        let o = |id, wr, combos, strong| BenchOption {
            champion_id: id,
            mine: false,
            wr,
            games: 0,
            combos,
            strong,
        };
        let ids = |v: &[BenchOption]| v.iter().map(|x| x.champion_id).collect::<Vec<_>>();
        let mut aram = vec![
            o(1, Some(48.0), 0, false),
            o(2, Some(53.0), 0, false),
            o(3, None, 0, false),
        ];
        sort_bench(&mut aram);
        assert_eq!(ids(&aram), [2, 1, 3]);
        let mut mayhem = vec![
            o(1, None, 5, false),
            o(2, None, 0, false),
            o(3, None, 1, true),
        ];
        sort_bench(&mut mayhem);
        assert_eq!(ids(&mayhem), [3, 1, 2]);
    }

    #[test]
    fn bench_does_not_depend_on_suggest_picks() {
        assert!(bench_wanted(true, Mode::Aram));
        assert!(bench_wanted(true, Mode::Mayhem));
        assert!(!bench_wanted(false, Mode::Aram), "fora da seleção");
        assert!(!bench_wanted(true, Mode::Rift));
        assert!(!bench_wanted(true, Mode::Other));
    }
}
