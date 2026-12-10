//! Cola entre o cliente, o `profile.json`, o lolalytics e as telas inicial e de fim de partida.
//! No cliente, só GET: o seu elo, o seu histórico e as partidas que você jogou. Da partida, só os
//! campos de `game.rs` (nenhum nome). Da tela de fim (`eog-stats-block`), só `gameId` e o campeão e o
//! time do `localPlayer`: ela traz nomes, PUUIDs e as credenciais do chat pós-jogo.

use crate::app::{Shared, update};
use crate::assets::lolalytics_slug;
use crate::game::{Game, RIFT_MAP};
use crate::lcu::{Lcu, LcuError};
use crate::lola::Lolalytics;
use crate::lola::averages::{self, Reference};
use crate::opgg::{OpGg, RiotId};
use crate::profile::{self, Compare, Home, Ladder, Line, Store};
use crate::progress::{self, FACTS_V, FocusChoice, GameProgress, LivePlan, Pillar, Progress};
use crate::review::{self, Review};
use crate::scout::{int, text};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};
use tokio::sync::Mutex;

const HISTORY: &str =
    "/lol-match-history/v1/products/lol/current-summoner/matches?begIndex=0&endIndex=19";
const RANKED: &str = "/lol-ranked/v1/current-ranked-stats";
const LP: &str = "/lol-ranked/v1/current-lp-change-notification";
/// Campeões × lane buscados no lolalytics para a comparação da tela inicial (1 requisição cada).
const MAX_COMBOS: usize = 6;
/// Partidas lidas que ficam na memória (voltar a uma não busca de novo).
const MAX_CACHED: usize = 12;
/// Espera entre as partidas lidas em segundo plano.
const GAP: Duration = Duration::from_millis(1500);
/// A evolução no OP.GG muda a cada poucos dias: no máximo uma consulta a cada 30 min.
pub const OPGG_EVERY: i64 = 30 * 60 * 1000;
/// Pedida na tela (botão de atualizar, partida aberta sem o link): no máximo a cada 2 min.
pub const OPGG_ASKED: i64 = 2 * 60 * 1000;
/// O `fill` grava o `profile.json` a cada tantas partidas lidas: ler todas as guardadas leva muito
/// tempo (`GAP` cada) e fechar o app no meio não perde o que já foi lido.
const SAVE_EVERY: usize = 20;
/// Timeline que o cliente diz não existir (404) só marca a partida como perdida depois deste tempo
/// do fim dela (ms): logo depois da partida ela pode ainda não ter sido gerada.
const TIMELINE_GRACE: i64 = 24 * 60 * 60 * 1000;
/// Com tantas partidas com fatos, o app escolhe um foco sozinho (o jogador troca depois).
const AUTO_FOCUS: usize = 5;

pub struct Career {
    path: PathBuf,
    pub(crate) store: Mutex<Store>,
    games: Mutex<HashMap<i64, Arc<Game>>>,
    /// Leitura das partidas em segundo plano em andamento.
    filling: AtomicBool,
    /// Última partida terminada já tratada (a fase de fim chega em até três eventos).
    ended: AtomicI64,
    /// Hora da última consulta da evolução no OP.GG.
    opgg_at: AtomicI64,
    /// Partidas já lidas nesta sessão do app para os fatos (sem a timeline, não adianta repetir).
    /// A que o cliente diz não existir fica também no `profile.json` (`Line::gone`).
    tried: Mutex<HashSet<i64>>,
}

impl Career {
    pub fn new(path: PathBuf) -> Self {
        Self {
            store: Mutex::new(Store::load(&path)),
            path,
            games: Mutex::default(),
            filling: AtomicBool::new(false),
            ended: AtomicI64::new(0),
            opgg_at: AtomicI64::new(i64::MIN / 2),
            tried: Mutex::default(),
        }
    }

    pub(crate) fn save(&self, store: &mut Store) {
        if let Err(e) = store.save(&self.path) {
            eprintln!("[perfil] não gravou: {e}");
        }
    }
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| i64::try_from(d.as_millis()).ok())
        .unwrap_or(0)
}

/// Avisa a janela que o perfil mudou (ela pede os dados de novo).
fn changed(app: &AppHandle) {
    let _ = app.emit_to(crate::MAIN, "career", ());
}

/// Na seleção e na partida o app não fica lendo partidas velhas.
async fn busy(shared: &Shared) -> bool {
    matches!(
        shared.snapshot.lock().await.phase.as_str(),
        "ChampSelect" | "GameStart" | "InProgress" | "Reconnect"
    )
}

/// Lê do cliente a conta, o elo e as 20 últimas partidas e, com a opção ligada, o OP.GG (no
/// máximo a cada `opgg_every` ms). Com o cliente fechado, só o OP.GG, pela conta da última conexão.
pub async fn refresh(app: &AppHandle, shared: &Arc<Shared>, opgg_every: i64) {
    let Some(lcu) = shared.lcu.read().await.clone() else {
        opgg_sync(app, shared, opgg_every).await;
        return;
    };
    let Ok(me) = lcu.get("/lol-summoner/v1/current-summoner").await else {
        return;
    };
    let ranked = lcu.get(RANKED).await.ok();
    let history = lcu.get(HISTORY).await.ok();
    let region = lcu.get("/riotclient/region-locale").await.ok();
    {
        let mut store = shared.career.store.lock().await;
        let Some(a) = store.log_in(&me) else { return };
        if let Some(r) = region
            .as_ref()
            .map(|v| text(v, "region"))
            .filter(|r| !r.is_empty())
        {
            a.region = r.to_string();
        }
        if let Some(r) = &ranked {
            profile::record_ranks(a, r, now());
        }
        for line in history
            .as_ref()
            .map(profile::parse_history)
            .unwrap_or_default()
        {
            a.merge(line);
        }
        shared.career.save(&mut store);
    }
    changed(app);
    let (app, shared) = (app.clone(), shared.clone());
    tauri::async_runtime::spawn(async move {
        opgg_sync(&app, &shared, opgg_every).await;
        // Cópia do histórico (pasta e nuvem, se ligadas), antes da leitura longa das partidas.
        crate::backup::sync(&app, &shared, false).await;
        fill(&app, &shared, &lcu).await;
    });
}

/// Hora de consultar o OP.GG de novo? Marca a consulta (só uma passa por vez).
fn opgg_due(at: &AtomicI64, every: i64, t: i64) -> bool {
    let last = at.load(Ordering::SeqCst);
    t - last >= every
        && at
            .compare_exchange(last, t, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
}

/// Com a opção do OP.GG ligada, junta à evolução os registros que o OP.GG guardou (de antes do app,
/// inclusive: o cliente não tem histórico de PDL), o elo de agora, o pico da temporada e o fim e o
/// pico das passadas, com as datas em que cada temporada acabou; e liga as suas partidas às do
/// OP.GG (o link da página de cada uma). Manda só o **seu** Riot ID, com a região guardada: não
/// precisa do cliente aberto. No máximo uma vez a cada `every` ms; nunca na seleção nem na partida.
pub async fn opgg_sync(app: &AppHandle, shared: &Arc<Shared>, every: i64) {
    if !shared.settings.lock().await.overlay.opgg || busy(shared).await {
        return;
    }
    let (key, id, region) = {
        let store = shared.career.store.lock().await;
        let Some(a) = store.current() else { return };
        let id = RiotId {
            name: a.name.clone(),
            tag: a.tag.clone(),
        };
        (store.last.clone(), id, a.region.clone())
    };
    let Some(api) = OpGg::new(&region) else {
        return;
    };
    if !opgg_due(&shared.career.opgg_at, every, now()) {
        return;
    }
    let found = api.evolution(id.clone()).await;
    let games = api.matches(id).await;
    let mut store = shared.career.store.lock().await;
    // A conta pode ter trocado durante a consulta.
    if store.last != key {
        return;
    }
    let Some(a) = store.current_mut() else { return };
    let mut changed_any = games.is_some_and(|g| a.link_opgg(&g));
    if let Some(found) = found {
        for (ladder, list) in &found.ranks {
            changed_any |= a.import_ranks(*ladder, list);
        }
        let ends: Vec<_> = found
            .ends
            .iter()
            .map(|&(id, end)| profile::SeasonEnd { id, end })
            .collect();
        changed_any |= a.import_seasons(&ends);
        if found.current > 0 && a.current_season != found.current {
            a.current_season = found.current;
            changed_any = true;
        }
    }
    if changed_any {
        shared.career.save(&mut store);
        drop(store);
        changed(app);
    }
}

/// Lê, uma por vez, as partidas que `to_fill` escolhe: as ranqueadas recentes sem o detalhe
/// (participação em abates, CS aos 10, ouro aos 15) e todas as do Rift guardadas sem os fatos do
/// progresso ou sem as mortes (retroativo do plano da seleção). Cada partida é lida uma vez só por
/// sessão do app; a que o cliente diz não existir mais fica marcada (`Line::gone`) e não volta.
async fn fill(app: &AppHandle, shared: &Arc<Shared>, lcu: &Lcu) {
    let career = &shared.career;
    if career.filling.swap(true, Ordering::SeqCst) {
        return;
    }
    let (key, todo) = {
        let store = career.store.lock().await;
        let todo = store.current().map(to_fill).unwrap_or_default();
        (store.last.clone(), todo)
    };
    let todo = untried(&*career.tried.lock().await, todo);
    let mut pending = 0;
    for line in todo {
        tokio::time::sleep(GAP).await;
        if busy(shared).await {
            // As que sobraram continuam fora de `tried`: a próxima chamada lê.
            break;
        }
        let (game, gone) = match load_answer(career, lcu, line.id).await {
            // Cliente fechado: esta e as que sobraram ficam para a próxima vez.
            Answer::Offline => break,
            Answer::Game(g, no_timeline) => {
                let ended = line.created + line.duration * 1000;
                (Some(g), is_gone(false, no_timeline, now() - ended))
            }
            Answer::NotFound => (None, is_gone(true, false, 0)),
            // Erro passageiro: tenta de novo na próxima sessão do app.
            Answer::Failed => (None, false),
        };
        // Só conta como tentada quando o cliente responde.
        career.tried.lock().await.insert(line.id);
        if let Some(game) = &game
            && store_detail(shared, &key, game, &line).await
        {
            pending += 1;
        }
        if gone && mark_gone(shared, &key, line.id).await {
            pending += 1;
        }
        if pending >= SAVE_EVERY {
            pending = 0;
            save_and_tell(app, career).await;
        }
    }
    if pending > 0 {
        save_and_tell(app, career).await;
    }
    career.filling.store(false, Ordering::SeqCst);
}

async fn save_and_tell(app: &AppHandle, career: &Career) {
    let mut store = career.store.lock().await;
    career.save(&mut store);
    drop(store);
    changed(app);
}

/// O que o `fill` lê de novo, na ordem: as ranqueadas recentes sem o detalhe e depois **todas** as
/// partidas do Rift guardadas (sem refeitas, das mais novas para as mais velhas) sem os fatos ou com
/// fatos de uma versão mais velha (`Facts::v` < `FACTS_V`: sem as mortes, `Facts::deaths_log`, ou
/// sem as causas e o foco). Nunca as que o cliente disse não ter mais.
fn to_fill(a: &profile::Account) -> Vec<Line> {
    let mut todo: Vec<Line> = Ladder::ALL
        .into_iter()
        .flat_map(|l| a.recent(l))
        .filter(|g| g.detail.is_none() && !g.gone)
        .cloned()
        .collect();
    let old = a
        .games
        .iter()
        .filter(|g| !g.remake && g.rift() && !g.gone)
        .filter(|g| {
            g.detail
                .as_ref()
                .and_then(|d| d.facts.as_ref())
                .is_none_or(|f| f.deaths_log.is_none() || f.v < FACTS_V)
        });
    for g in old {
        if !todo.iter().any(|t| t.id == g.id) {
            todo.push(g.clone());
        }
    }
    todo
}

/// A partida não existe mais no cliente e não adianta tentar de novo: 404 no detalhe, ou 404 na
/// timeline (nas duas tentativas) de uma partida que acabou há mais de `TIMELINE_GRACE` ms.
fn is_gone(details_404: bool, timeline_404: bool, ended_ago: i64) -> bool {
    details_404 || (timeline_404 && ended_ago > TIMELINE_GRACE)
}

/// Marca a partida `id` da conta `key` como perdida no cliente.
async fn mark_gone(shared: &Shared, key: &str, id: i64) -> bool {
    let mut store = shared.career.store.lock().await;
    store.accounts.get_mut(key).is_some_and(|a| a.mark_gone(id))
}

/// As partidas de `todo` que ainda não foram tentadas nesta sessão do app. Uma partida entra em
/// `tried` só quando o `fill` chega a ela (mesmo que o cliente não a ache): se o laço para no meio
/// (seleção ou partida), as que sobraram ficam para a próxima vez.
fn untried(tried: &HashSet<i64>, todo: Vec<Line>) -> Vec<Line> {
    todo.into_iter()
        .filter(|g| !tried.contains(&g.id))
        .collect()
}

/// Completa a linha com o detalhe da partida, na conta de onde ela veio.
async fn store_detail(shared: &Shared, key: &str, game: &Game, line: &Line) -> bool {
    let Some(me) = game.find(line.pid, line.team, line.champion) else {
        return false;
    };
    let mut store = shared.career.store.lock().await;
    store
        .accounts
        .get_mut(key)
        .is_some_and(|a| a.merge(Line::from_game(game, me)))
}

/// O que o cliente respondeu ao pedir uma partida.
enum Answer<G> {
    /// Veio (com ou sem a timeline); `true` = o cliente respondeu 404 à timeline nas duas vezes.
    Game(G, bool),
    /// 404 no detalhe: o cliente não tem a partida.
    NotFound,
    /// Outro erro do cliente (500, resposta que não se entende): pode dar certo outro dia.
    Failed,
    /// Sem conexão com o cliente (fechou ou reiniciou).
    Offline,
}

/// Como um erro do cliente conta. Só o 404 diz que a partida não existe.
fn answer_of<G>(e: &LcuError) -> Answer<G> {
    match e {
        LcuError::Http { status: 404, .. } => Answer::NotFound,
        LcuError::Net(_) => Answer::Offline,
        _ => Answer::Failed,
    }
}

/// Detalhe e timeline de uma partida. Sem a timeline (o cliente às vezes responde 500), segue sem.
async fn fetch_answer(lcu: &Lcu, id: i64) -> Answer<Game> {
    let details = match lcu.get(&format!("/lol-match-history/v1/games/{id}")).await {
        Ok(v) => v,
        Err(e) => return answer_of(&e),
    };
    let path = format!("/lol-match-history/v1/game-timelines/{id}");
    let mut timeline = lcu.get(&path).await;
    if timeline.is_err() {
        tokio::time::sleep(Duration::from_millis(800)).await;
        timeline = lcu.get(&path).await;
    }
    let no_timeline = matches!(timeline, Err(LcuError::Http { status: 404, .. }));
    match Game::parse(&details, timeline.ok().as_ref()) {
        Some(g) => Answer::Game(g, no_timeline),
        None => Answer::Failed,
    }
}

async fn fetch(lcu: &Lcu, id: i64) -> Option<Game> {
    match fetch_answer(lcu, id).await {
        Answer::Game(g, _) => Some(g),
        _ => None,
    }
}

/// A partida, da memória ou do cliente.
async fn load(career: &Career, lcu: &Lcu, id: i64) -> Option<Arc<Game>> {
    match load_answer(career, lcu, id).await {
        Answer::Game(g, _) => Some(g),
        _ => None,
    }
}

async fn load_answer(career: &Career, lcu: &Lcu, id: i64) -> Answer<Arc<Game>> {
    if let Some(g) = career.games.lock().await.get(&id) {
        return Answer::Game(g.clone(), false);
    }
    let (game, no_timeline) = match fetch_answer(lcu, id).await {
        Answer::Game(g, t) => (Arc::new(g), t),
        Answer::NotFound => return Answer::NotFound,
        Answer::Failed => return Answer::Failed,
        Answer::Offline => return Answer::Offline,
    };
    // Sem a timeline não fica guardada: da próxima vez ela pode vir.
    if !game.frames.is_empty() {
        let mut cache = career.games.lock().await;
        if cache.len() >= MAX_CACHED {
            cache.clear();
        }
        cache.insert(id, game.clone());
    }
    Answer::Game(game, no_timeline)
}

/// A linha de uma partida **sua** (do histórico da conta em uso). `None` = não é sua.
pub async fn own_line(shared: &Shared, id: i64) -> Option<crate::profile::Line> {
    shared
        .career
        .store
        .lock()
        .await
        .current()?
        .line(id)
        .cloned()
}

/// O link da partida `id` (sua) no OP.GG. Sem ele, e com a opção ligada, pergunta ao OP.GG pelas
/// suas partidas recentes (no máximo a cada 2 min): a partida que acabou de terminar pode já estar lá.
pub async fn match_opgg(app: &AppHandle, shared: &Arc<Shared>, id: i64) -> Option<String> {
    let url = |store: &Store| store.current().and_then(|a| a.opgg_url(id));
    let recent = {
        let store = shared.career.store.lock().await;
        if let Some(u) = url(&store) {
            return Some(u);
        }
        // O OP.GG dá as 20 últimas: partida mais velha que as 20 guardadas não adianta pedir.
        let a = store.current()?;
        a.games.iter().take(20).any(|g| g.id == id)
    };
    if !recent {
        return None;
    }
    opgg_sync(app, shared, OPGG_ASKED).await;
    url(&*shared.career.store.lock().await)
}

/// Elo do lolalytics igual ao seu na fila (sem elo, prata).
pub async fn same_tier(shared: &Shared, queue: i64) -> &'static str {
    let store = shared.career.store.lock().await;
    let tier = store
        .current()
        .map_or("", |a| a.tier_for(queue))
        .to_ascii_lowercase();
    averages::known_tier(&tier).unwrap_or("silver")
}

/// Seu histórico contra cada inimigo da seleção como oponente de rota (`matchups.rs`). Vazio com a
/// opção desligada, fora da seleção do Rift ou sem conta vista.
pub async fn matchups(shared: &Shared, enemies: &[i64]) -> Vec<crate::matchups::Record> {
    let on = shared.settings.lock().await.matchup_history;
    let (in_select, mode, mine) = {
        let s = shared.snapshot.lock().await;
        (s.in_champ_select, s.mode, s.champion_id)
    };
    if !crate::plan::allowed(on, in_select, mode) {
        return Vec::new();
    }
    let store = shared.career.store.lock().await;
    store.current().map_or_else(Vec::new, |a| {
        crate::matchups::records(&a.games, enemies, mine)
    })
}

/// "Seu plano" na seleção (`history.rs`), com o mesmo portão do histórico no confronto: a rota é a
/// sua posição na seleção (sem ela, a mais jogada nas 20 últimas do Rift) e o campeão, o da tela.
/// `None` com a opção desligada, fora da seleção do Rift ou sem conta vista.
pub async fn history_plan(shared: &Shared) -> Option<crate::history::HistoryPlan> {
    let on = shared.settings.lock().await.own_plan;
    let (in_select, mode, champion) = {
        let s = shared.snapshot.lock().await;
        (s.in_champ_select, s.mode, s.champion_id)
    };
    if !crate::plan::allowed(on, in_select, mode) {
        return None;
    }
    let position = crate::app::my_lane(shared).await;
    let store = shared.career.store.lock().await;
    let a = store.current()?;
    let index = crate::history::rule_lane(position.as_deref(), &a.games);
    Some(crate::history::plan(&a.games, index, champion))
}

/// A regra ativa para a partida que começa (`history::active_rule`, a mesma do "Seu plano"): a rota é
/// a sua posição na seleção (sem ela, a mais jogada nas 20 últimas do Rift). Vai para o
/// `Snapshot::live_rule` (tela de carregamento) e para o aviso do overlay (`LivePlan::rule`).
pub async fn live_rule(shared: &Shared) -> Option<&'static str> {
    let position = crate::app::my_lane(shared).await;
    let store = shared.career.store.lock().await;
    let a = store.current()?;
    crate::history::active_rule(
        &a.games,
        crate::history::rule_lane(position.as_deref(), &a.games),
    )
}

/// O que a tela inicial mostra. `None` = o app ainda não viu nenhuma conta.
pub async fn home(shared: &Shared) -> Option<Home> {
    shared.career.store.lock().await.current().map(Home::of)
}

async fn slug(shared: &Shared, champion: i64) -> Option<String> {
    let assets = shared.assets.read().await;
    Some(lolalytics_slug(&assets.as_ref()?.champion(champion)?.alias))
}

/// Elo do lolalytics com que se comparar numa partida da fila: o seguinte ao seu.
pub async fn next_tier(shared: &Shared, queue: i64) -> &'static str {
    let store = shared.career.store.lock().await;
    averages::next_tier(store.current().map_or("", |a| a.tier_for(queue)))
}

/// Você contra o próximo elo na fila. Busca no lolalytics a média de cada campeão × lane mais
/// jogado nas ranqueadas recentes (cache de 6 h, 1 requisição por segundo).
pub async fn compare(shared: &Shared, ladder: Ladder) -> Result<Compare, String> {
    let (target, combos) = {
        let store = shared.career.store.lock().await;
        let a = store
            .current()
            .ok_or_else(|| crate::t!("err.clientClosed"))?;
        (a.target(ladder), a.combos(ladder))
    };
    let mut refs: BTreeMap<(i64, String), Reference> = BTreeMap::new();
    let mut error = None;
    for (champion, lane) in combos.into_iter().take(MAX_COMBOS) {
        let Some(slug) = slug(shared, champion).await else {
            continue;
        };
        match averages::fetch(&shared.lola, &slug, &lane, target).await {
            Ok(Some(r)) => {
                refs.insert((champion, lane), r);
            }
            Ok(None) => {}
            Err(e) => error = Some(e),
        }
    }
    if let (true, Some(e)) = (refs.is_empty(), error) {
        return Err(e);
    }
    let store = shared.career.store.lock().await;
    Ok(store
        .current()
        .map(|a| a.compare(ladder, &refs))
        .unwrap_or_default())
}

/// A análise de uma partida sua, contra o elo `tier` (sem ele ou desconhecido, o próximo do seu).
pub async fn review(
    app: &AppHandle,
    shared: &Arc<Shared>,
    id: i64,
    tier: Option<String>,
) -> Result<Review, String> {
    let missing = || crate::t!("review.unavailable");
    let (key, line) = {
        let store = shared.career.store.lock().await;
        let line = store.current().and_then(|a| a.line(id)).cloned();
        (store.last.clone(), line.ok_or_else(missing)?)
    };
    let cached = shared.career.games.lock().await.get(&id).cloned();
    let game = match cached {
        Some(g) => g,
        None => {
            let lcu = shared.lcu.read().await.clone();
            let lcu = lcu.ok_or_else(|| crate::t!("err.clientClosed"))?;
            load(&shared.career, &lcu, id).await.ok_or_else(missing)?
        }
    };
    let me = game
        .find(line.pid, line.team, line.champion)
        .ok_or_else(missing)?;
    if store_detail(shared, &key, &game, &line).await {
        let mut store = shared.career.store.lock().await;
        shared.career.save(&mut store);
        drop(store);
        changed(app);
    }
    let (line, usual, target, habits, rule) = {
        let store = shared.career.store.lock().await;
        let a = store.accounts.get(&key).ok_or_else(missing)?;
        let line = a.line(id).cloned().unwrap_or(line);
        let target = tier
            .as_deref()
            .and_then(averages::known_tier)
            .unwrap_or_else(|| averages::next_tier(a.tier_for(line.queue)));
        (
            line.clone(),
            a.usual(&line),
            target,
            review::recurring(&a.games),
            crate::history::game_rule(&a.games, id),
        )
    };
    let reference = match slug(shared, line.champion).await {
        Some(slug) if line.rift() => averages::fetch(&shared.lola, &slug, &line.lane, target)
            .await
            .ok()
            .flatten(),
        _ => None,
    };
    let mut r = review::review(&game, me, &line, reference, usual.as_ref());
    r.recurring = habits;
    r.rule = rule;
    // A regra que a análise mostrou (no elo de sempre) vira a do foco guardado: os fatos só sabem
    // a da partida sem a referência do elo (`review::plain_focus`).
    if tier.is_none() {
        let rule = r.focus.as_ref().map(|f| f.rule);
        let mut store = shared.career.store.lock().await;
        if store
            .accounts
            .get_mut(&key)
            .is_some_and(|a| a.set_game_focus(id, rule))
        {
            shared.career.save(&mut store);
            drop(store);
            changed(app);
        }
    }
    Ok(r)
}

// ---------------------------------------------------------------- progresso

/// CS por minuto do próximo elo na solo (a mesma comparação da tela inicial; cache de 6 h).
async fn reference_cs(shared: &Shared) -> Option<f64> {
    let c = compare(shared, Ladder::Solo).await.ok()?;
    c.gaps.iter().find(|g| g.id == "cs").map(|g| g.reference)
}

/// O progresso da conta em uso. Sem foco ainda e com partidas o bastante, o app escolhe um (o
/// pilar sugerido) e guarda: a meta passa a valer a partir de agora.
pub async fn progress(shared: &Shared) -> Option<Progress> {
    let reference = reference_cs(shared).await;
    let mut store = shared.career.store.lock().await;
    let t = now();
    let a = store.current_mut()?;
    let catalog = crate::achievements::current();
    // Foco que o app escolheu num pilar que não existe na rota dele (o farm do suporte, de antes
    // dos pilares por rota; sem rota guardada, a mais jogada agora): o app escolhe de novo.
    let main = progress::main_lane(&a.games);
    if !a.focus.is_empty()
        && a.focus.iter().all(|c| c.suggested)
        && a.focus
            .iter()
            .any(|c| !progress::focus_fits(c, main.as_deref()))
    {
        a.focus.clear();
    }
    let (mut p, _) = progress::compute(&a.games, &a.focus, reference, t, &catalog);
    if !a.focus.is_empty() || p.games < AUTO_FOCUS {
        return Some(p);
    }
    a.focus = vec![FocusChoice {
        pillar: progress::suggest(&p.pillars),
        since: t,
        suggested: true,
        lane: progress::main_lane(&a.games),
    }];
    a.focus_at = t;
    p = progress::compute(&a.games, &a.focus, reference, t, &catalog).0;
    shared.career.save(&mut store);
    Some(p)
}

/// O que uma partida sua trouxe (metas, medalhas, recordes e cada pilar contra a sua mediana).
pub async fn game_progress(shared: &Shared, id: i64) -> Option<GameProgress> {
    let store = shared.career.store.lock().await;
    let a = store.current()?;
    progress::compute(
        &a.games,
        &a.focus,
        None,
        now(),
        &crate::achievements::current(),
    )
    .1
    .remove(&id)
}

/// Troca o foco (1 ou 2 pilares). Os que continuam guardam a meta; os novos começam agora.
pub async fn set_focus(
    app: &AppHandle,
    shared: &Shared,
    pillars: &[Pillar],
) -> Result<Option<Progress>, String> {
    if pillars.is_empty() || pillars.len() > progress::MAX_FOCUS {
        return Err(format!("1 a {} pilares", progress::MAX_FOCUS));
    }
    {
        let mut store = shared.career.store.lock().await;
        let a = store
            .current_mut()
            .ok_or_else(|| crate::t!("err.clientClosed"))?;
        let lane = progress::main_lane(&a.games);
        // Só os pilares da sua rota (`Pillar::fits`): um que ela não tem sai (a janela só mostra os
        // dela, mas um foco de antes pode vir junto).
        let index = lane.as_deref().and_then(crate::scout::lane_index);
        let pillars: Vec<Pillar> = pillars.iter().copied().filter(|p| p.fits(index)).collect();
        if pillars.is_empty() {
            return Err(format!("1 a {} pilares", progress::MAX_FOCUS));
        }
        a.focus = progress::choose(&a.focus, &pillars, now(), lane.as_deref());
        a.focus_at = now();
        shared.career.save(&mut store);
    }
    changed(app);
    Ok(progress(shared).await)
}

/// O que o overlay precisa do seu progresso na partida (metas do foco, conquistas que acendem ao
/// vivo, o recorde de CS aos 10 e a regra ativa, `live_rule`).
pub async fn live_plan(shared: &Shared) -> LivePlan {
    let rule = live_rule(shared).await;
    let store = shared.career.store.lock().await;
    let mut plan = store.current().map_or_else(LivePlan::default, |a| {
        let catalog = crate::achievements::current();
        LivePlan::of(
            &progress::compute(&a.games, &a.focus, None, now(), &catalog).0,
            &catalog,
        )
    });
    plan.rule = rule;
    plan
}

/// Partida que interessa: contra jogadores (fila), no Rift ou no ARAM.
fn worth(session: &Value) -> bool {
    let data = &session["gameData"];
    let custom = data.get("isCustomGame").and_then(Value::as_bool) == Some(true);
    let mode = text(&data["queue"], "gameMode");
    !custom && matches!(mode, "CLASSIC" | "ARAM" | "KIWI")
}

/// Fim de partida: espera o cliente ter os dados, guarda a partida e o PDL e abre a janela na análise
/// (se a configuração deixa).
pub async fn game_ended(app: AppHandle, shared: Arc<Shared>) {
    let Some(lcu) = shared.lcu.read().await.clone() else {
        return;
    };
    let Ok(session) = lcu.get("/lol-gameflow/v1/session").await else {
        return;
    };
    let id = int(&session["gameData"], "gameId");
    if id <= 0 || !worth(&session) || shared.career.ended.swap(id, Ordering::SeqCst) == id {
        return;
    }
    let Some(line) = wait_for_game(&lcu, &shared, id).await else {
        eprintln!("[perfil] a partida não apareceu no cliente");
        refresh(&app, &shared, OPGG_EVERY).await;
        return;
    };
    let (remake, ladder) = (line.remake, line.ladder());
    {
        let mut store = shared.career.store.lock().await;
        if let Some(a) = store.current_mut() {
            a.merge(line);
        }
        shared.career.save(&mut store);
    }
    changed(&app);
    let wanted = shared.settings.lock().await.post_game;
    // Já está em outra seleção ou partida: a análise fica no histórico.
    if !remake && !busy(&shared).await {
        update(&app, &shared, |s| s.post_game = id).await;
        if wanted {
            crate::show_main(&app);
        }
    }
    // O aviso de PDL chega alguns segundos depois.
    for _ in 0..20 {
        if ladder.is_none() || remake {
            break;
        }
        if let Ok(v) = lcu.get(LP).await
            && let Some(lp) = profile::parse_lp(&v, id)
        {
            // Grava já: o `refresh` abaixo não grava com o cliente fechado, e o aviso não volta.
            let mut store = shared.career.store.lock().await;
            if store.current_mut().is_some_and(|a| a.set_lp(id, lp)) {
                shared.career.save(&mut store);
                drop(store);
                changed(&app);
            }
            break;
        }
        tokio::time::sleep(Duration::from_secs(3)).await;
    }
    refresh(&app, &shared, OPGG_EVERY).await;
}

/// Espera a partida aparecer no cliente (até 2 min).
async fn wait_for_game(lcu: &Lcu, shared: &Shared, id: i64) -> Option<Line> {
    for attempt in 0..40 {
        // Quem é você nela: o campeão e o time da tela de fim.
        let eog = lcu
            .get("/lol-end-of-game/v1/eog-stats-block")
            .await
            .unwrap_or_default();
        let me = &eog["localPlayer"];
        let mut who =
            (int(&eog, "gameId") == id).then(|| (0, int(me, "teamId"), int(me, "championId")));
        // Tela de fim já fechada ("Jogar novamente"): o seu histórico também diz (leva uns 5 s).
        if who.is_none() && attempt >= 3 {
            let history = lcu.get(HISTORY).await.unwrap_or_default();
            who = profile::parse_history(&history)
                .into_iter()
                .find(|l| l.id == id)
                .map(|l| (l.pid, l.team, l.champion));
        }
        if let Some((pid, team, champion)) = who
            && let Some(game) = load(&shared.career, lcu, id).await
            && let Some(i) = game.find(pid, team, champion)
        {
            return Some(Line::from_game(&game, i));
        }
        tokio::time::sleep(Duration::from_secs(3)).await;
    }
    None
}

/// O cliente e a sua conta, para os comandos de terminal (só GET).
async fn cli_account(store: &mut Store) -> Option<(Lcu, &mut profile::Account)> {
    let Some(lcu) = crate::lcu::discover().and_then(|c| Lcu::new(&c).ok()) else {
        println!("cliente: fechado (lockfile não encontrado)");
        return None;
    };
    let me = lcu
        .get("/lol-summoner/v1/current-summoner")
        .await
        .unwrap_or_default();
    let Some(a) = store.log_in(&me) else {
        println!("conta: não lida");
        return None;
    };
    Some((lcu, a))
}

/// `--progresso`: os fatos das suas 20 últimas partidas do Rift e o progresso que sairia deles,
/// com o foco que o app sugeriria. Só GET; nada é gravado.
pub async fn progress_cli() {
    let mut store = Store::default();
    let Some((lcu, a)) = cli_account(&mut store).await else {
        return;
    };
    let lines = profile::parse_history(&lcu.get(HISTORY).await.unwrap_or_default());
    for line in lines.into_iter().filter(|l| !l.remake && l.rift()) {
        let Some(game) = fetch(&lcu, line.id).await else {
            println!("{}: o cliente não respondeu", line.id);
            continue;
        };
        let Some(i) = game.find(line.pid, line.team, line.champion) else {
            continue;
        };
        let full = Line::from_game(&game, i);
        println!(
            "{} {} {}: {:?}",
            line.id,
            line.lane,
            if line.win { "vitória" } else { "derrota" },
            full.detail.as_ref().and_then(|d| d.facts.as_ref())
        );
        a.merge(full);
    }
    let catalog = crate::achievements::current();
    let (mut p, _) = progress::compute(&a.games, &a.focus, None, now(), &catalog);
    if p.games >= AUTO_FOCUS {
        a.focus = vec![FocusChoice {
            pillar: p.suggested,
            since: now() - 7 * 86_400_000,
            suggested: true,
            lane: progress::main_lane(&a.games),
        }];
        p = progress::compute(&a.games, &a.focus, None, now(), &catalog).0;
        println!(
            "(foco de exemplo: {:?} valendo desde 7 dias atrás)",
            p.suggested
        );
    }
    println!("{p:#?}");
}

/// `--plano [rota] [campeão]`: o "Seu plano" (`history.rs`) das partidas guardadas no
/// `profile.json` da última conta vista, para a rota (sem ela, a mais jogada nas 20 últimas do Rift)
/// e o campeão (id; 0 = nenhum). Só lê o arquivo: nada vai ao cliente e nada é gravado. Sem nomes.
pub fn plan_cli(lane: Option<String>, champion: i64) {
    let path = std::env::var_os("APPDATA")
        .map_or_else(std::env::temp_dir, PathBuf::from)
        .join("dev.nickmaglowsch.lobbycompanion")
        .join("profile.json");
    let Some(store) = std::fs::read(&path)
        .ok()
        .and_then(|b| serde_json::from_slice::<Store>(&b).ok())
    else {
        return println!("profile.json: ausente ou ilegível");
    };
    let Some(a) = store.current() else {
        return println!("conta: nenhuma guardada");
    };
    let rift = a.games.iter().filter(|g| !g.remake && g.rift());
    let facts = |g: &&Line| g.detail.as_ref().and_then(|d| d.facts.as_ref()).cloned();
    let with_deaths = rift
        .clone()
        .filter(|g| facts(g).is_some_and(|f| f.deaths_log.is_some()))
        .count();
    let with_tags = rift
        .clone()
        .filter(|g| facts(g).is_some_and(|f| f.v >= FACTS_V))
        .count();
    println!(
        "partidas guardadas: {} ({} do Rift, {with_deaths} com as mortes, {with_tags} com as causas, {} perdidas no cliente)",
        a.games.len(),
        rift.count(),
        a.games.iter().filter(|g| g.gone).count()
    );
    let lane = lane.or_else(|| progress::main_lane(&a.games));
    let index = lane
        .as_deref()
        .and_then(|l| crate::scout::LANES.iter().position(|x| *x == l));
    println!("rota pedida: {lane:?}");
    let plan = crate::history::plan(&a.games, index, champion);
    println!("{plan:#?}");
    match &plan.tag {
        Some(t) => println!("causa mais comum: {} ({} de {})", t.key.id(), t.n, t.total),
        None => println!("causa mais comum: nenhuma acima do corte"),
    }
    match &plan.rule {
        Some(r) => println!(
            "regra ativa: {} (cumprida em {} das {} partidas com ela em que dava para conferir)",
            r.rule, r.kept, r.games
        ),
        None => println!("regra ativa: nenhuma"),
    }
    match &plan.lost_phase {
        Some(p) => println!(
            "fase em que o ouro mais cai nas derrotas: {:?} ({} de {})",
            p.key, p.n, p.total
        ),
        None => println!("fase das derrotas: nenhuma acima do corte"),
    }
    // A regra de cada partida guardada, como a análise mostraria (as 20 mais novas do Rift).
    for l in a.games.iter().filter(|g| !g.remake && g.rift()).take(20) {
        println!(
            "{} {} {}: {:?}",
            l.id,
            l.lane,
            if l.win { "vitória" } else { "derrota" },
            crate::history::game_rule(&a.games, l.id)
        );
    }
}

/// `--perfil`: o seu elo, o histórico e a comparação com o próximo elo. `--partida [id]`: a análise
/// (da última, sem o id). Só GET; nada é gravado.
pub async fn cli(id: Option<i64>, home: bool) {
    let mut store = Store::default();
    let Some((lcu, a)) = cli_account(&mut store).await else {
        return;
    };
    if let Ok(r) = lcu.get(RANKED).await {
        profile::record_ranks(a, &r, now());
    }
    for line in profile::parse_history(&lcu.get(HISTORY).await.unwrap_or_default()) {
        a.merge(line);
    }
    let assets = crate::assets::Assets::load(&lcu).await.unwrap_or_default();
    let name = |id: i64| {
        assets
            .champion(id)
            .map_or_else(|| id.to_string(), |c| c.name.clone())
    };
    let slug = |id: i64| assets.champion(id).map(|c| lolalytics_slug(&c.alias));
    let lola = Lolalytics::new(std::env::temp_dir().join("lobby-companion-cli"));
    if home {
        for l in Ladder::ALL {
            println!("{l:?}: {:?} → {}", a.rank(l), a.target(l));
            let mut refs = BTreeMap::new();
            for (champion, lane) in a.combos(l).into_iter().take(MAX_COMBOS) {
                let Some(slug) = slug(champion) else { continue };
                let r = averages::fetch(&lola, &slug, &lane, a.target(l)).await;
                println!(
                    "  {} {lane}: {:?}",
                    name(champion),
                    r.as_ref().map(|r| r.as_ref().map(|r| &r.averages))
                );
                if let Ok(Some(r)) = r {
                    refs.insert((champion, lane), r);
                }
            }
            println!("{:#?}", a.compare(l, &refs));
        }
        for g in &a.games {
            println!(
                "{} fila {} {} {} {} {}/{}/{} CS {} ouro {} {}",
                g.id,
                g.queue,
                if g.remake {
                    "refeita"
                } else if g.win {
                    "vitória"
                } else {
                    "derrota"
                },
                name(g.champion),
                g.lane,
                g.kills,
                g.deaths,
                g.assists,
                g.cs,
                g.gold,
                g.patch
            );
        }
        if let Ok(v) = lcu.get(LP).await {
            println!("PDL: {:?}", profile::parse_lp(&v, int(&v, "gameId")));
        }
        return;
    }
    let Some(line) = a
        .games
        .iter()
        .find(|g| id.map_or(!g.remake && g.map == RIFT_MAP, |id| g.id == id))
        .cloned()
    else {
        return println!("partida: não está no seu histórico");
    };
    let Some(game) = fetch(&lcu, line.id).await else {
        return println!("partida: o cliente não respondeu");
    };
    let Some(i) = game.find(line.pid, line.team, line.champion) else {
        return println!("partida: você não foi achado nela");
    };
    let line = Line::from_game(&game, i);
    let target = averages::next_tier(a.tier_for(line.queue));
    let reference = match slug(line.champion) {
        Some(s) if line.rift() => averages::fetch(&lola, &s, &line.lane, target)
            .await
            .ok()
            .flatten(),
        _ => None,
    };
    let mut r = review::review(&game, i, &line, reference, a.usual(&line).as_ref());
    // Só com as 20 do histórico do cliente (sem o `profile.json`): a regra sai das que têm os fatos.
    a.merge(line.clone());
    r.rule = crate::history::game_rule(&a.games, line.id);
    println!("{r:#?}");
    for d in &r.deaths {
        let tags: Vec<&str> = d.tags.iter().map(|t| t.id()).collect();
        println!(
            "morte {}:{:02} {:?}: causas {tags:?}, ouro no bolso {:?}",
            d.t / 60_000,
            d.t / 1000 % 60,
            d.kind,
            d.gold
        );
    }
    match &r.focus {
        Some(f) => println!(
            "foco: ponto {} → regra {} (momentos {:?})",
            f.tip, f.rule, f.times
        ),
        None => println!("foco: nenhum (sem pontos a melhorar)"),
    }
    let clock = |t: i64| format!("{}:{:02}", t / 60_000, t / 1000 % 60);
    match &r.lost_phase {
        Some(p) => println!("perdida em: {:?} (ouro do time {:+})", p.phase, p.gold),
        None => println!("perdida em: — (vitória ou fora do Rift)"),
    }
    for m in &r.missed {
        println!(
            "sem você {} {:?} {:?}: {}",
            clock(m.t),
            m.kind,
            m.objective,
            if m.dead {
                "você estava morto".to_string()
            } else {
                format!("a {} u", m.distance)
            }
        );
    }
    let replay: Vec<String> = r
        .replay
        .iter()
        .map(|m| format!("{} {:?}", clock(m.t), m.kind))
        .collect();
    println!("para rever: {replay:?}; boa para rever: {}", r.close);
    match &r.rule {
        Some(x) => println!(
            "regra da partida: {} → {} (cumprida em {} das {})",
            x.rule,
            if x.kept { "cumpriu" } else { "não cumpriu" },
            x.kept_games,
            x.games
        ),
        None => println!("regra da partida: nenhuma (ou não dá para conferir pelos fatos)"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opgg_is_asked_at_most_once_per_interval() {
        let at = AtomicI64::new(i64::MIN / 2);
        assert!(opgg_due(&at, OPGG_EVERY, 1_000));
        assert!(!opgg_due(&at, OPGG_EVERY, 1_000 + OPGG_ASKED));
        // Pedida na tela, a espera é menor.
        assert!(opgg_due(&at, OPGG_ASKED, 1_000 + OPGG_ASKED));
        assert!(!opgg_due(&at, OPGG_ASKED, 1_000 + OPGG_ASKED + 1));
    }

    fn lines(ids: &[i64]) -> Vec<Line> {
        ids.iter()
            .map(|&id| Line {
                id,
                ..Line::default()
            })
            .collect()
    }

    fn ids(todo: &[Line]) -> Vec<i64> {
        todo.iter().map(|g| g.id).collect()
    }

    use crate::game::tests::{details, timeline};
    use crate::testing::{FakeLcu, TempDir, block_on, shared};
    use serde_json::json;

    #[test]
    fn only_games_against_players_on_rift_or_aram_count() {
        let s = |mode: &str, custom: bool| json!({"gameData": {"isCustomGame": custom, "queue": {"gameMode": mode}}});
        assert!(worth(&s("CLASSIC", false)));
        assert!(worth(&s("ARAM", false)));
        assert!(worth(&s("KIWI", false)));
        assert!(!worth(&s("CLASSIC", true)), "personalizada");
        assert!(!worth(&s("CHERRY", false)), "Arena");
        assert!(!worth(&s("TFT", false)));
        assert!(!worth(&json!({})));
    }

    #[test]
    fn games_without_timeline_are_not_kept() {
        let fake = FakeLcu::start();
        fake.get("/lol-match-history/v1/games/77", &details());
        // Sem a timeline (o cliente às vezes responde 500): a partida vem, mas não fica guardada.
        fake.on(
            "GET",
            "/lol-match-history/v1/game-timelines/77",
            500,
            &json!({"message": "ocupado"}),
        );
        let dir = TempDir::new("career-load");
        let career = Career::new(dir.join("profile.json"));
        let game = block_on(load(&career, &fake.lcu, 77)).expect("partida sem timeline");
        assert!(game.frames.is_empty());
        let timelines = |f: &FakeLcu| {
            f.requests()
                .iter()
                .filter(|r| r.path.contains("game-timelines"))
                .count()
        };
        assert_eq!(timelines(&fake), 2, "tenta a timeline mais uma vez");
        assert!(block_on(career.games.lock()).is_empty());
        // Com a timeline: guardada; a próxima leitura não vai ao cliente.
        fake.get("/lol-match-history/v1/game-timelines/77", &timeline(vec![]));
        let game = block_on(load(&career, &fake.lcu, 77)).unwrap();
        assert!(!game.frames.is_empty());
        let before = fake.requests().len();
        block_on(load(&career, &fake.lcu, 77)).unwrap();
        assert_eq!(fake.requests().len(), before);
        // Partida que o cliente não tem: nada.
        assert!(block_on(load(&career, &fake.lcu, 5)).is_none());
    }

    #[test]
    fn finished_game_is_found_by_the_end_screen_without_names() {
        let fake = FakeLcu::start();
        fake.get("/lol-match-history/v1/games/77", &details())
            .get("/lol-match-history/v1/game-timelines/77", &timeline(vec![]))
            .get(
                "/lol-end-of-game/v1/eog-stats-block",
                &json!({"gameId": 77, "localPlayer": {"teamId": 100, "championId": 102,
                        "summonerName": "Fulano", "puuid": "segredo"}}),
            );
        let dir = TempDir::new("career-wait");
        let shared = shared(&dir, |_| {});
        let line = block_on(wait_for_game(&fake.lcu, &shared, 77)).expect("achou a partida");
        assert_eq!((line.id, line.champion, line.team), (77, 102, 100));
        assert!(line.win);
        let text = format!("{line:?}");
        for secret in ["Fulano", "segredo"] {
            assert!(!text.contains(secret), "{secret} vazou: {text}");
        }
        // O placar com nomes nunca é pedido aqui.
        assert!(fake.requests().iter().all(|r| r.method == "GET"));
    }

    #[test]
    fn fill_reads_every_rift_game_without_the_deaths_newest_first() {
        use crate::profile::{Account, Detail};
        use crate::progress::{FACTS_V, Facts};
        let rift = |id: i64, facts: Option<Facts>| Line {
            id,
            created: 10_000 - id,
            map: RIFT_MAP,
            lane: "top".into(),
            detail: facts.map(|f| Detail {
                facts: Some(f),
                ..Default::default()
            }),
            ..Default::default()
        };
        let with_deaths = || Facts {
            deaths_log: Some(vec![]),
            v: FACTS_V,
            ..Default::default()
        };
        let mut a = Account::default();
        // 60 partidas sem as mortes (mais que as 40 de antes), a 61ª já com elas.
        for id in 1..=60 {
            a.merge(rift(id, Some(Facts::default())));
        }
        a.merge(rift(61, Some(with_deaths())));
        a.merge(rift(62, None));
        // Refeita, ARAM e a que o cliente disse não ter mais ficam de fora.
        a.merge(Line {
            remake: true,
            ..rift(63, None)
        });
        a.merge(Line {
            map: 12,
            lane: String::new(),
            ..rift(64, None)
        });
        a.merge(rift(65, None));
        assert!(a.mark_gone(65));
        assert!(!a.mark_gone(65), "já marcada");
        // Com as mortes, mas da versão de antes das causas (fase 2): lida de novo.
        a.merge(rift(
            66,
            Some(Facts {
                v: FACTS_V - 1,
                ..with_deaths()
            }),
        ));
        let todo = ids(&to_fill(&a));
        let mut want: Vec<i64> = (1..=60).collect();
        want.extend([62, 66]);
        assert_eq!(todo, want, "das mais novas para as mais velhas");
        // A marca fica quando o histórico do cliente traz a partida de novo.
        a.merge(rift(65, None));
        assert!(a.line(65).unwrap().gone);
    }

    #[test]
    fn only_not_found_marks_a_game_as_gone() {
        // 404 no detalhe: o cliente não tem a partida.
        assert!(is_gone(true, false, 0));
        // 404 na timeline só depois de um dia: logo depois da partida ela pode não ter saído.
        assert!(!is_gone(false, true, TIMELINE_GRACE));
        assert!(is_gone(false, true, TIMELINE_GRACE + 1));
        assert!(!is_gone(false, false, i64::MAX));
        let fake = FakeLcu::start();
        fake.on(
            "GET",
            "/lol-match-history/v1/games/1",
            500,
            &json!({"message": "ocupado"}),
        )
        .get("/lol-match-history/v1/games/2", &details())
        .on(
            "GET",
            "/lol-match-history/v1/game-timelines/2",
            500,
            &json!({"message": "ocupado"}),
        )
        .get("/lol-match-history/v1/games/3", &details());
        let dir = TempDir::new("career-gone");
        let career = Career::new(dir.join("profile.json"));
        let answer = |id| block_on(load_answer(&career, &fake.lcu, id));
        // Erro passageiro: não marca.
        assert!(matches!(answer(1), Answer::Failed));
        assert!(matches!(answer(2), Answer::Game(_, false)));
        // Não combinado no teste = 404.
        assert!(matches!(answer(3), Answer::Game(_, true)));
        assert!(matches!(answer(4), Answer::NotFound));
        // Cliente fechado: nem marca nem conta como tentada.
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .and_then(|l| l.local_addr())
            .unwrap()
            .port();
        let lcu = Lcu::at_port(port);
        assert!(matches!(
            block_on(load_answer(&career, &lcu, 5)),
            Answer::Offline
        ));
    }

    #[test]
    fn fill_interrompido_deixa_as_restantes_para_depois() {
        let mut tried = HashSet::new();
        let todo = untried(&tried, lines(&[1, 2, 3, 4]));
        assert_eq!(ids(&todo), [1, 2, 3, 4]);
        // O laço leu a 1 (o cliente não achou a 2, que conta como tentada) e parou na seleção.
        tried.insert(1);
        tried.insert(2);
        let todo = untried(&tried, lines(&[1, 2, 3, 4]));
        assert_eq!(ids(&todo), [3, 4]);
        // Depois de ler tudo, nada volta na mesma sessão do app.
        tried.extend([3, 4]);
        assert!(untried(&tried, lines(&[1, 2, 3, 4])).is_empty());
    }
}
