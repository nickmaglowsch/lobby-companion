//! Scout do time inimigo (pedido explícito do usuário em 2026-11-30): elo solo e flex, sequência de
//! vitórias ou derrotas, quanto joga com o campeão e se está fora da rota. Aparece no overlay, na
//! tela de carregamento e com a tecla do placar.
//!
//! É a única exceção à regra de não ler PUUIDs de outros jogadores, com estes limites:
//! - só com a partida já começando (`GameStart`/`InProgress`/`Reconnect` **na própria sessão**):
//!   na seleção de campeões ninguém é lido;
//! - só os inimigos **visíveis**. A Riot proíbe identificar ou analisar quem o jogo esconde ("Products
//!   cannot identify or analyze players who are deliberately hidden by the game"). O cliente deixa
//!   quem usa o modo streamer fora de `teamOne`/`teamTwo`, mas o põe em `playerChampionSelections`
//!   **com o PUUID**: essa lista nunca é lida. Perfil privado também fica oculto, e sem resposta
//!   sobre a privacidade nada é pedido;
//! - nomes e Riot IDs nunca são lidos; o PUUID vive só nas variáveis da busca (nada de `Debug`, log,
//!   arquivo ou janela) e morre com ela. Os erros do LCU trazem o caminho: são descartados;
//! - só GET no cliente. Nada vai para fora do PC.

use crate::lcu::Lcu;
use crate::live::{Game, Team};
use futures_util::future::{join, join_all};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

/// Lanes na ordem do placar (os ids do app).
pub(crate) const LANES: [&str; 5] = ["top", "jungle", "middle", "bottom", "support"];
const RIFT_MAP: i64 = 11;
const SOLO_QUEUE: i64 = 420;
const FLEX_QUEUE: i64 = 440;
/// Filas do Rift que contam: normal, solo, às cegas, flex, rápida e relâmpago.
const RIFT_QUEUES: [i64; 6] = [400, SOLO_QUEUE, 430, FLEX_QUEUE, 480, 490];
/// Partidas pedidas por inimigo (o cliente responde 20 por vez, em 4 a 7 s).
const HISTORY: u32 = 20;
/// Partida mais curta que isto (segundos) foi refeita.
const REMAKE: i64 = 300;
/// Botas completas (o que a missão do atirador põe em `roleBoundItem`; visto em 2026-12-01).
const BOOTS: [i64; 9] = [3006, 3008, 3009, 3010, 3020, 3047, 3111, 3117, 3158];
/// Golpear: caçador.
const SMITE: i64 = 11;
/// Fora da rota só com uma amostra mínima.
const MIN_ROLE_GAMES: u32 = 8;
/// Com menos maestria que isto (e quase nenhuma partida recente), é novo no campeão.
const NEW_MASTERY: u64 = 12_000;

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default, rename_all = "camelCase")]
pub struct Rank {
    /// "GOLD"; nunca vazio (sem elo, a linha traz `None`).
    pub tier: String,
    /// 1 a 4; 0 nos elos sem divisão.
    pub division: u8,
    pub lp: i64,
    pub wins: u32,
    pub losses: u32,
}

/// Quanto o inimigo joga com o campeão da partida.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Habit {
    /// Boa parte das partidas recentes é com ele.
    Main,
    /// Quase nenhuma partida e pouca maestria.
    New,
}

/// Uma linha do scout: um inimigo, sem nada que o identifique além do campeão.
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub champion_id: i64,
    /// Perfil privado (ou escondido pelo jogo): só o campeão aparece.
    pub hidden: bool,
    /// Ainda buscando.
    pub loading: bool,
    pub solo: Option<Rank>,
    pub flex: Option<Rank>,
    /// Positiva = vitórias seguidas; negativa = derrotas seguidas; 0 = menos de 2 ou sem dados.
    pub streak: i32,
    /// Partidas recentes com este campeão.
    pub games: u32,
    pub wins: u32,
    pub mastery: Option<u64>,
    pub habit: Option<Habit>,
    /// Lane que mais joga, só quando está fora da rota.
    pub off_role: Option<&'static str>,
    /// Lane nesta partida (a da API da partida vence a da sessão).
    #[serde(skip)]
    lane: Option<usize>,
    /// Partidas recentes por lane.
    #[serde(skip)]
    roles: [u32; 5],
}

/// O que a janela desenha.
#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub rows: Vec<Row>,
    /// Inimigos que o jogo esconde (modo streamer): só a contagem.
    pub hidden: u32,
}

/// Um inimigo visível na sessão do gameflow. Sem `Debug` de propósito: tem o PUUID.
struct Enemy {
    champion_id: i64,
    puuid: String,
    lane: Option<usize>,
}

/// Os inimigos visíveis e quantos o jogo esconde.
struct Enemies {
    list: Vec<Enemy>,
    hidden: u32,
}

fn lane_index(position: &str) -> Option<usize> {
    Some(match position.to_ascii_uppercase().as_str() {
        "TOP" => 0,
        "JUNGLE" => 1,
        "MIDDLE" | "MID" => 2,
        "BOTTOM" | "BOT" => 3,
        "UTILITY" | "SUPPORT" => 4,
        _ => return None,
    })
}

/// PUUID que dá para pôr num caminho (e que não é o vazio dos bots e dos escondidos).
fn usable_puuid(p: &str) -> bool {
    p.len() >= 32
        && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        && p.bytes().any(|b| b != b'0' && b != b'-')
}

pub(crate) fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}

pub(crate) fn int(v: &Value, k: &str) -> i64 {
    v.get(k).and_then(Value::as_i64).unwrap_or(0)
}

fn count(v: &Value, k: &str) -> u32 {
    u32::try_from(int(v, k)).unwrap_or(0)
}

fn len_u32<T>(v: &[T]) -> u32 {
    u32::try_from(v.len()).unwrap_or(u32::MAX)
}

/// O jogo mostra este jogador? Sem o campo, vale estar na lista do time.
fn visible(p: &Value) -> bool {
    matches!(
        text(p, "nameVisibilityType").to_ascii_uppercase().as_str(),
        "" | "VISIBLE" | "UNHIDDEN"
    )
}

/// A sessão é de uma partida do Summoner's Rift já começando (e não da seleção), contra jogadores?
fn rift_game(session: &Value) -> bool {
    let queue = &session["gameData"]["queue"];
    matches!(
        text(session, "phase"),
        "GameStart" | "InProgress" | "Reconnect"
    ) && int(&session["map"], "id") == RIFT_MAP
        && text(queue, "gameMode") == "CLASSIC"
        && text(queue, "category") != "VersusAi"
}

/// O outro time, achado pelo seu PUUID; sem ele (o cliente esconde você), pelo lado que a API da
/// partida diz ou pelo seu campeão. `None` = a sessão ainda não tem os times.
fn enemies(
    session: &Value,
    my_puuid: &str,
    my_champion: i64,
    my_team: Option<Team>,
) -> Option<Enemies> {
    let data = session.get("gameData")?;
    let one = data.get("teamOne")?.as_array()?;
    let two = data.get("teamTwo")?.as_array()?;
    let me = |p: &Value| !my_puuid.is_empty() && text(p, "puuid") == my_puuid;
    let champion = |p: &Value| my_champion > 0 && int(p, "championId") == my_champion;
    let side = if one.iter().any(me) {
        Team::Order
    } else if two.iter().any(me) {
        Team::Chaos
    } else if let Some(t) = my_team {
        t
    } else {
        // Às cegas os dois times podem ter o mesmo campeão: aí não dá para saber.
        match (one.iter().any(champion), two.iter().any(champion)) {
            (true, false) => Team::Order,
            (false, true) => Team::Chaos,
            _ => return None,
        }
    };
    let (allies, others) = match side {
        Team::Order => (one, two),
        Team::Chaos => (two, one),
    };
    // Sem ninguém do outro lado a lista ainda não chegou (ou é treino sozinho).
    if others.is_empty() || others.iter().any(|p| int(p, "championId") <= 0) {
        return None;
    }
    let list: Vec<Enemy> = others
        .iter()
        .filter(|p| visible(p) && usable_puuid(text(p, "puuid")))
        .map(|p| Enemy {
            champion_id: int(p, "championId"),
            puuid: text(p, "puuid").to_string(),
            lane: lane_index(text(p, "selectedPosition")),
        })
        .collect();
    // Em personalizadas faltar gente é normal, e bot não é jogador escondido.
    let custom = data.get("isCustomGame").and_then(Value::as_bool) == Some(true);
    let size = count(&data["queue"], "numPlayersPerTeam").max(len_u32(allies));
    let hidden = if custom {
        0
    } else {
        size.saturating_sub(len_u32(&list))
    };
    Some(Enemies { list, hidden })
}

/// Elo de uma fila em `ranked-stats`. `None` = sem elo.
pub(crate) fn rank(stats: &Value, queue: &str) -> Option<Rank> {
    let q = stats
        .get("queues")?
        .as_array()?
        .iter()
        .find(|q| text(q, "queueType") == queue)?;
    let tier = text(q, "tier");
    if matches!(tier, "" | "NONE" | "UNRANKED") {
        return None;
    }
    let apex = matches!(tier, "MASTER" | "GRANDMASTER" | "CHALLENGER");
    let division = match text(q, "division") {
        _ if apex => 0,
        "I" => 1,
        "II" => 2,
        "III" => 3,
        "IV" => 4,
        _ => 0,
    };
    Some(Rank {
        tier: tier.to_string(),
        division,
        lp: int(q, "leaguePoints"),
        wins: count(q, "wins"),
        losses: count(q, "losses"),
    })
}

/// Partida recente de um jogador.
#[derive(Debug, Clone, PartialEq)]
struct Past {
    created: i64,
    queue: i64,
    champion: i64,
    win: bool,
    lane: Option<usize>,
}

/// Lane da partida: a missão de rota (`roleBoundItem`), o Golpear e, por fim, a lane do histórico
/// (que erra bastante: fora da rota do mapa ela vem "NONE").
pub(crate) fn past_lane(p: &Value) -> Option<usize> {
    match int(&p["stats"], "roleBoundItem") {
        1200 | 1220..=1222 => return Some(0),
        1204 | 1205 | 1209..=1211 => return Some(1),
        1201 | 1206 => return Some(2),
        1202 | 1207 => return Some(3),
        // 2055 = sentinela de controle, no lugar que a missão do suporte abre.
        1203 | 1208 | 2055 => return Some(4),
        // Missão do atirador cumprida: o lugar passa a ser das botas.
        id if BOOTS.contains(&id) => return Some(3),
        _ => {}
    }
    if int(p, "spell1Id") == SMITE || int(p, "spell2Id") == SMITE {
        return Some(1);
    }
    let t = &p["timeline"];
    match (text(t, "lane"), text(t, "role")) {
        ("TOP", _) => Some(0),
        ("MIDDLE" | "MID", _) => Some(2),
        ("BOTTOM" | "BOT", "CARRY" | "DUO_CARRY") => Some(3),
        ("BOTTOM" | "BOT", "SUPPORT" | "DUO_SUPPORT") => Some(4),
        _ => None,
    }
}

/// Partidas do Rift que terminaram, da mais nova para a mais velha. O cliente guarda a resposta por
/// jogador e pode devolver outra página que não a pedida (visto em 2026-11-30): sem o começo, nada
/// vale.
fn history(v: &Value) -> Vec<Past> {
    let games = &v["games"];
    if int(games, "gameIndexBegin") > 0 {
        return Vec::new();
    }
    let mut out: Vec<Past> = games["games"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|g| {
            // A lista traz só o jogador pedido; se um dia vier mais gente, não adivinha quem é.
            let [p] = g.get("participants")?.as_array()?.as_slice() else {
                return None;
            };
            let stats = p.get("stats")?;
            let flag = |k: &str| stats.get(k).and_then(Value::as_bool);
            let queue = int(g, "queueId");
            let remake = int(g, "gameDuration") < REMAKE
                || flag("gameEndedInEarlySurrender") == Some(true)
                || text(g, "endOfGameResult").starts_with("Abort");
            let win = flag("win")?;
            (RIFT_QUEUES.contains(&queue) && !remake).then(|| Past {
                created: int(g, "gameCreation"),
                queue,
                champion: int(p, "championId"),
                win,
                lane: past_lane(p),
            })
        })
        .collect();
    out.sort_by_key(|p| std::cmp::Reverse(p.created));
    out
}

/// Sequência nas ranqueadas (sem nenhuma, em todas do Rift): 3 = três vitórias seguidas.
fn streak(games: &[Past]) -> i32 {
    let ranked = |p: &Past| matches!(p.queue, SOLO_QUEUE | FLEX_QUEUE);
    let any = games.iter().any(ranked);
    let mut wins = games.iter().filter(|p| !any || ranked(p)).map(|p| p.win);
    let Some(last) = wins.next() else {
        return 0;
    };
    match wins.take_while(|w| *w == last).count() {
        0 => 0,
        n => {
            let n = i32::try_from(n + 1).unwrap_or(i32::MAX);
            if last { n } else { -n }
        }
    }
}

fn habit(games: u32, total: u32, mastery: Option<u64>) -> Option<Habit> {
    if games >= 5 && games * 10 >= total * 3 {
        Some(Habit::Main)
    } else if games <= 2 && total > 0 && mastery.is_some_and(|m| m < NEW_MASTERY) {
        Some(Habit::New)
    } else {
        None
    }
}

impl Row {
    fn new(e: &Enemy) -> Self {
        Self {
            champion_id: e.champion_id,
            loading: true,
            lane: e.lane,
            ..Default::default()
        }
    }
    /// Só o campeão fica.
    fn hide(&mut self) {
        *self = Self {
            champion_id: self.champion_id,
            hidden: true,
            lane: self.lane,
            ..Default::default()
        };
    }
    fn set_history(&mut self, games: &[Past]) {
        self.streak = streak(games);
        (self.games, self.wins) = games
            .iter()
            .filter(|p| p.champion == self.champion_id)
            .fold((0, 0), |(n, w), p| (n + 1, w + u32::from(p.win)));
        self.roles = [0; 5];
        for lane in games.iter().filter_map(|p| p.lane) {
            self.roles[lane] += 1;
        }
        self.habit = habit(self.games, len_u32(games), self.mastery);
    }
    /// A lane que mais joga, se a desta partida é no máximo 15% das recentes.
    fn find_off_role(&self) -> Option<&'static str> {
        let lane = self.lane?;
        let total: u32 = self.roles.iter().sum();
        if total < MIN_ROLE_GAMES || self.roles[lane] * 100 > total * 15 {
            return None;
        }
        let best = (0..LANES.len()).max_by_key(|i| self.roles[*i])?;
        Some(LANES[best])
    }
}

/// O scout de uma partida, entre a busca e o laço do overlay. Sem PUUIDs.
#[derive(Debug, Default)]
pub struct Scouting {
    view: View,
    /// Seu lado, quando a API da partida já disse.
    my_team: Option<Team>,
}

impl Scouting {
    /// O quadro de agora. `game` (só na partida) traz a lane certa e quem o jogo esconde; `alias` é
    /// o do campeão (a chave na API da partida).
    pub fn view(
        &mut self,
        game: Option<(&Game, Team)>,
        alias: &dyn Fn(i64) -> Option<String>,
    ) -> Option<View> {
        if let Some((game, mine)) = game {
            self.my_team = Some(mine);
            for row in &mut self.view.rows {
                let Some(alias) = alias(row.champion_id) else {
                    continue;
                };
                let player = game
                    .players
                    .iter()
                    .find(|p| p.team != mine && p.alias.eq_ignore_ascii_case(&alias));
                if let Some(p) = player {
                    if p.hidden {
                        row.hide();
                    }
                    row.lane = lane_index(&p.position).or(row.lane);
                }
            }
        }
        if self.view.rows.is_empty() {
            return None;
        }
        let mut view = self.view.clone();
        for row in &mut view.rows {
            row.off_role = row.find_off_role();
        }
        // Ordem do placar quando a lane de todos é conhecida; senão a do cliente.
        if view.rows.iter().all(|r| r.lane.is_some()) {
            view.rows.sort_by_key(|r| r.lane);
        }
        Some(view)
    }
    /// Linha do campeão. A que já está escondida não recebe mais nada.
    fn row(&mut self, champion_id: i64, f: impl FnOnce(&mut Row)) {
        let row = self
            .view
            .rows
            .iter_mut()
            .find(|r| r.champion_id == champion_id && !r.hidden);
        if let Some(r) = row {
            f(r);
        }
    }
}

/// GET que descarta o erro (o texto dele traz o caminho, com o PUUID). Tenta 3 vezes.
async fn get(lcu: &Lcu, path: &str) -> Option<Value> {
    for wait in [0, 700, 2000] {
        if wait > 0 {
            tokio::time::sleep(Duration::from_millis(wait)).await;
        }
        if let Ok(v) = lcu.get(path).await {
            return Some(v);
        }
    }
    None
}

/// Muda a linha de um inimigo.
type Change = Box<dyn FnOnce(&mut Row) + Send>;

/// Busca um inimigo e vai pondo na linha dele o que chega: o elo antes, o histórico depois.
async fn fetch_enemy(lcu: &Lcu, e: Enemy, put: &(dyn Fn(i64, Change) + Send + Sync)) {
    let Enemy {
        champion_id, puuid, ..
    } = e;
    // Perfil privado (ou sem resposta): nada mais é pedido. Da resposta só se lê `privacy`.
    let public = get(lcu, &format!("/lol-summoner/v2/summoners/puuid/{puuid}"))
        .await
        .is_some_and(|s| text(&s, "privacy") == "PUBLIC");
    if !public {
        put(champion_id, Box::new(Row::hide));
        return;
    }
    let ranked = format!("/lol-ranked/v1/ranked-stats/{puuid}");
    let mastery = format!("/lol-champion-mastery/v1/{puuid}/champion-mastery");
    let matches = format!(
        "/lol-match-history/v1/products/lol/{puuid}/matches?begIndex=0&endIndex={}",
        HISTORY - 1
    );
    let quick = async {
        let (ranked, mastery) = join(get(lcu, &ranked), get(lcu, &mastery)).await;
        let solo = ranked.as_ref().and_then(|r| rank(r, "RANKED_SOLO_5x5"));
        let flex = ranked.as_ref().and_then(|r| rank(r, "RANKED_FLEX_SR"));
        let points = mastery.map(|m| {
            crate::lola::extra::parse_mastery(&m)
                .into_iter()
                .find(|(c, _)| *c == champion_id)
                .map_or(0, |(_, p)| p)
        });
        put(
            champion_id,
            Box::new(move |r| {
                r.solo = solo;
                r.flex = flex;
                r.mastery = points;
            }),
        );
    };
    let ((), past) = join(quick, get(lcu, &matches)).await;
    let past = past.map(|v| history(&v)).unwrap_or_default();
    put(
        champion_id,
        Box::new(move |r| {
            r.set_history(&past);
            r.loading = false;
        }),
    );
}

/// Espera a sessão ter os times e busca os inimigos visíveis, até `running` dizer que a partida
/// acabou. `with` roda a função com o `Scouting` da partida travado.
pub async fn run(
    lcu: Lcu,
    my_champion: i64,
    running: impl Fn() -> bool + Send + Sync,
    with: impl Fn(&mut dyn FnMut(&mut Scouting)) + Send + Sync,
) {
    let me = get(&lcu, "/lol-summoner/v1/current-summoner").await;
    let my_puuid = me.as_ref().map_or("", |m| text(m, "puuid"));
    let mut found = None;
    for _ in 0..60 {
        if !running() {
            return;
        }
        if let Some(session) = get(&lcu, "/lol-gameflow/v1/session").await
            && rift_game(&session)
        {
            let mut team = None;
            with(&mut |s| team = s.my_team);
            found = enemies(&session, my_puuid, my_champion, team);
            if found.is_some() {
                break;
            }
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    let Some(Enemies { list, hidden }) = found else {
        eprintln!("[overlay] scout: nenhum time para ler (outro modo?)");
        return;
    };
    eprintln!(
        "[overlay] scout: {} inimigos visíveis, {hidden} escondidos",
        list.len()
    );
    with(&mut |s| {
        s.view = View {
            rows: list.iter().map(Row::new).collect(),
            hidden,
        };
    });
    let put = |champion: i64, change: Change| {
        let mut change = Some(change);
        with(&mut |s| {
            if let Some(f) = change.take() {
                s.row(champion, f);
            }
        });
    };
    join_all(list.into_iter().map(|e| fetch_enemy(&lcu, e, &put))).await;
    if running() {
        eprintln!("[overlay] scout: pronto");
    }
}

/// `cargo run -- --scout`: o que o scout lê da partida aberta, sem nada que identifique jogadores
/// (só nomes de campos, contagens e as linhas que a janela mostraria). Só GET.
pub async fn diag() {
    let lcu = crate::lcu::discover().and_then(|c| Lcu::new(&c).ok());
    let Some(lcu) = lcu else {
        println!("cliente: fechado (lockfile não encontrado)");
        return;
    };
    let Some(session) = get(&lcu, "/lol-gameflow/v1/session").await else {
        println!("sem partida aberta");
        return;
    };
    println!(
        "fase {:?}, vale para o scout: {}",
        text(&session, "phase"),
        rift_game(&session)
    );
    if !rift_game(&session) {
        return;
    }
    for side in ["teamOne", "teamTwo"] {
        let team = session["gameData"][side].as_array();
        for p in team.into_iter().flatten() {
            println!(
                "{side}: campeão {}, posição {:?}, visibilidade {:?}, PUUID usável: {}, campos {:?}",
                int(p, "championId"),
                text(p, "selectedPosition"),
                text(p, "nameVisibilityType"),
                usable_puuid(text(p, "puuid")),
                p.as_object().map(|o| o.keys().collect::<Vec<_>>())
            );
        }
    }
    let state = std::sync::Mutex::new(Scouting::default());
    let with = |f: &mut dyn FnMut(&mut Scouting)| {
        f(&mut state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner));
    };
    let start = std::time::Instant::now();
    run(lcu, 0, || start.elapsed().as_secs() < 20, &with).await;
    with(&mut |s| {
        for r in s.view(None, &|_| None).unwrap_or_default().rows {
            println!("{r:?}");
        }
    });
    println!("{:.1} s", start.elapsed().as_secs_f64());
}

/// Linhas de exemplo do modo de ajuste (números inventados).
pub fn preview() -> View {
    let rank = |tier: &str, division, lp, wins, losses| {
        Some(Rank {
            tier: tier.into(),
            division,
            lp,
            wins,
            losses,
        })
    };
    let row = |champion_id, solo, flex, streak, (games, wins)| Row {
        champion_id,
        solo,
        flex,
        streak,
        games,
        wins,
        mastery: Some(152_000),
        ..Default::default()
    };
    let emerald = rank("EMERALD", 2, 40, 61, 54);
    let master = rank("MASTER", 0, 120, 140, 121);
    let mut rows = vec![
        row(122, emerald, rank("PLATINUM", 4, 12, 20, 22), -4, (9, 3)),
        row(64, rank("DIAMOND", 4, 8, 88, 80), None, 3, (5, 4)),
        row(99, rank("GOLD", 1, 71, 30, 33), None, 0, (1, 0)),
        row(222, master, rank("DIAMOND", 1, 33, 18, 10), 6, (11, 8)),
        row(412, None, rank("SILVER", 1, 5, 12, 15), -2, (4, 2)),
    ];
    rows[0].habit = Some(Habit::Main);
    rows[2].habit = Some(Habit::New);
    rows[2].mastery = Some(4_000);
    rows[2].off_role = Some("support");
    rows[3].habit = Some(Habit::Main);
    View { rows, hidden: 0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live::Player;
    use serde_json::json;

    // PUUIDs inventados, no formato do cliente.
    const ME: &str = "11111111-1111-1111-1111-111111111111";
    const A: &str = "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa";
    const B: &str = "bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb";
    const HIDDEN: &str = "cccccccc-cccc-cccc-cccc-cccccccccccc";

    fn session(phase: &str) -> Value {
        json!({
            "phase": phase,
            "map": {"id": 11},
            "gameData": {
                "isCustomGame": false,
                "queue": {"id": 420, "gameMode": "CLASSIC", "category": "PvP", "numPlayersPerTeam": 3},
                "teamOne": [{"puuid": ME, "championId": 31}, {"puuid": "x", "championId": 1},
                            {"puuid": "y", "championId": 2}],
                "teamTwo": [{"puuid": A, "championId": 64, "selectedPosition": "JUNGLE"},
                            {"puuid": B, "championId": 99, "selectedPosition": ""}],
                "playerChampionSelections": [{"puuid": HIDDEN, "championId": 104}]
            }
        })
    }

    #[test]
    fn only_reads_the_game_never_the_champ_select() {
        for phase in ["GameStart", "InProgress", "Reconnect"] {
            assert!(rift_game(&session(phase)));
        }
        for phase in ["ChampSelect", "Lobby", "EndOfGame", ""] {
            assert!(!rift_game(&session(phase)));
        }
        let mut aram = session("InProgress");
        aram["map"]["id"] = json!(12);
        assert!(!rift_game(&aram));
        let mut bots = session("InProgress");
        bots["gameData"]["queue"]["category"] = json!("VersusAi");
        assert!(!rift_game(&bots));
    }

    #[test]
    fn hidden_players_are_only_counted() {
        let e = enemies(&session("InProgress"), ME, 0, None).unwrap();
        let ids: Vec<_> = e.list.iter().map(|x| x.champion_id).collect();
        // O de `playerChampionSelections` (modo streamer) não entra.
        assert_eq!(ids, vec![64, 99]);
        assert_eq!(e.hidden, 1);
        assert_eq!(e.list[0].lane, Some(1));
        assert_eq!(e.list[1].lane, None);
        // Marcado como escondido, sem PUUID ou com o PUUID zerado: fora.
        for (key, value) in [
            ("nameVisibilityType", "HIDDEN"),
            ("puuid", ""),
            ("puuid", "00000000-0000-0000-0000-000000000000"),
            ("puuid", "aaaaaaaa/../bbbb-cccc-dddd-eeeeeeeeeeee"),
        ] {
            let mut s = session("InProgress");
            s["gameData"]["teamTwo"][0][key] = json!(value);
            let e = enemies(&s, ME, 0, None).unwrap();
            assert_eq!(e.list.len(), 1, "{key}={value}");
            assert_eq!(e.hidden, 2);
        }
    }

    #[test]
    fn finds_the_other_team() {
        let s = session("InProgress");
        let first = |e: Option<Enemies>| e.map(|e| e.list.len());
        // Sem o seu PUUID: pelo lado da API da partida, senão pelo seu campeão.
        assert_eq!(first(enemies(&s, "", 31, None)), Some(2));
        assert_eq!(first(enemies(&s, "", 0, Some(Team::Order))), Some(2));
        assert_eq!(first(enemies(&s, "", 0, None)), None);
        // O mesmo campeão nos dois times (às cegas) não diz nada.
        let mut blind = session("InProgress");
        blind["gameData"]["teamTwo"][0]["championId"] = json!(31);
        assert_eq!(first(enemies(&blind, "", 31, None)), None);
        // Times ainda vazios ou sem campeão.
        let mut empty = session("GameStart");
        empty["gameData"]["teamTwo"] = json!([]);
        assert_eq!(first(enemies(&empty, ME, 0, None)), None);
        let mut early = session("GameStart");
        early["gameData"]["teamTwo"][0]["championId"] = json!(0);
        assert_eq!(first(enemies(&early, ME, 0, None)), None);
    }

    #[test]
    fn reads_both_ranks() {
        let v = json!({"queues": [
            {"queueType": "RANKED_FLEX_SR", "tier": "PLATINUM", "division": "I", "leaguePoints": 68, "wins": 28, "losses": 40},
            {"queueType": "RANKED_SOLO_5x5", "tier": "MASTER", "division": "I", "leaguePoints": 120, "wins": 1, "losses": 2},
            {"queueType": "RANKED_TFT", "tier": "", "division": "NA"}
        ]});
        let flex = rank(&v, "RANKED_FLEX_SR").unwrap();
        assert_eq!(
            (flex.tier.as_str(), flex.division, flex.lp),
            ("PLATINUM", 1, 68)
        );
        assert_eq!((flex.wins, flex.losses), (28, 40));
        assert_eq!(rank(&v, "RANKED_SOLO_5x5").unwrap().division, 0);
        assert_eq!(rank(&v, "RANKED_TFT"), None);
        assert_eq!(rank(&json!({}), "RANKED_SOLO_5x5"), None);
    }

    fn game(created: i64, queue: i64, champion: i64, win: bool, quest: i64) -> Value {
        json!({
            "gameCreation": created, "queueId": queue, "gameDuration": 1800, "endOfGameResult": "GameComplete",
            "participants": [{"championId": champion, "spell1Id": 4, "spell2Id": 14,
                "stats": {"win": win, "roleBoundItem": quest, "gameEndedInEarlySurrender": false},
                "timeline": {"lane": "NONE", "role": "SUPPORT"}}]
        })
    }

    #[test]
    fn history_keeps_finished_rift_games_from_newest() {
        let mut remake = game(50, 420, 64, false, 1209);
        remake["gameDuration"] = json!(71);
        let mut aborted = game(60, 420, 64, false, 1209);
        aborted["endOfGameResult"] = json!("Abort_TooFewPlayers");
        let mut two = game(70, 420, 64, false, 1209);
        let extra = two["participants"][0].clone();
        two["participants"].as_array_mut().unwrap().push(extra);
        let page = |begin: i64| {
            json!({"games": {"gameIndexBegin": begin, "games": [
                game(1, 420, 64, true, 1209), game(3, 440, 99, false, 1206), remake, aborted, two,
                game(2, 450, 64, true, 0)
            ]}})
        };
        let h = history(&page(0));
        assert_eq!(h.iter().map(|p| p.created).collect::<Vec<_>>(), vec![3, 1]);
        assert_eq!(h[0].lane, Some(2));
        assert_eq!(h[1].lane, Some(1));
        // O cliente devolveu outra página (do cache dele): não são as últimas partidas.
        assert!(history(&page(20)).is_empty());
        assert!(history(&json!({})).is_empty());
    }

    #[test]
    fn lane_of_a_past_game() {
        let p = |quest: i64, spell: i64, lane: &str, role: &str| {
            past_lane(
                &json!({"spell1Id": 4, "spell2Id": spell, "stats": {"roleBoundItem": quest},
                              "timeline": {"lane": lane, "role": role}}),
            )
        };
        assert_eq!(p(1221, 12, "NONE", "SUPPORT"), Some(0));
        assert_eq!(p(1208, 14, "NONE", "SUPPORT"), Some(4));
        assert_eq!(p(0, 11, "NONE", "SUPPORT"), Some(1));
        // Missão cumprida: botas do atirador, sentinela de controle do suporte.
        assert_eq!(p(3006, 21, "NONE", "SUPPORT"), Some(3));
        assert_eq!(p(2055, 14, "NONE", "SUPPORT"), Some(4));
        assert_eq!(p(0, 14, "BOTTOM", "SUPPORT"), Some(4));
        assert_eq!(p(0, 7, "BOTTOM", "CARRY"), Some(3));
        assert_eq!(p(0, 14, "NONE", "SUPPORT"), None);
    }

    fn past(queue: i64, champion: i64, win: bool, lane: usize) -> Past {
        Past {
            created: 0,
            queue,
            champion,
            win,
            lane: Some(lane),
        }
    }

    #[test]
    fn streak_counts_ranked_first() {
        let g = |list: &[(i64, bool)]| -> Vec<Past> {
            list.iter().map(|(q, w)| past(*q, 1, *w, 0)).collect()
        };
        assert_eq!(
            streak(&g(&[(420, false), (440, false), (420, false), (420, true)])),
            -3
        );
        assert_eq!(streak(&g(&[(420, true), (400, false), (420, true)])), 2);
        assert_eq!(streak(&g(&[(420, true), (420, false)])), 0);
        assert_eq!(streak(&g(&[(400, false), (400, false)])), -2);
        assert_eq!(streak(&g(&[(420, true)])), 0);
        assert_eq!(streak(&[]), 0);
    }

    #[test]
    fn habit_needs_a_sample() {
        assert_eq!(habit(6, 20, Some(0)), Some(Habit::Main));
        assert_eq!(habit(5, 20, None), None);
        assert_eq!(habit(1, 20, Some(3_000)), Some(Habit::New));
        assert_eq!(habit(1, 20, Some(90_000)), None);
        // Maestria desconhecida ou nenhuma partida lida: não diz nada.
        assert_eq!(habit(0, 20, None), None);
        assert_eq!(habit(0, 0, Some(0)), None);
    }

    fn row(champion_id: i64, lane: Option<usize>) -> Row {
        Row {
            champion_id,
            lane,
            ..Default::default()
        }
    }

    #[test]
    fn off_role_compares_with_the_recent_games() {
        let mut games: Vec<Past> = (0..9).map(|_| past(420, 64, true, 1)).collect();
        games.push(past(420, 99, false, 2));
        let off = |lane: Option<usize>, games: &[Past]| {
            let mut r = row(64, lane);
            r.set_history(games);
            r.find_off_role()
        };
        assert_eq!(off(Some(0), &games), Some("jungle"));
        assert_eq!(off(Some(2), &games), Some("jungle"));
        assert_eq!(off(Some(1), &games), None);
        // Rota desconhecida (carregamento) ou poucas partidas: não diz nada.
        assert_eq!(off(None, &games), None);
        assert_eq!(off(Some(0), &games[..7]), None);
    }

    fn player(alias: &str, position: &str, team: Team, hidden: bool) -> Player {
        Player {
            alias: alias.into(),
            team,
            position: position.into(),
            items: Vec::new(),
            cs: 0,
            spells: [String::new(), String::new()],
            hidden,
        }
    }

    #[test]
    fn the_game_gives_the_lane_and_hides_players() {
        let mut s = Scouting {
            view: View {
                rows: vec![row(99, None), row(64, None)],
                hidden: 0,
            },
            my_team: None,
        };
        let alias = |id: i64| match id {
            99 => Some("Lux".to_string()),
            64 => Some("LeeSin".to_string()),
            _ => None,
        };
        s.row(64, |r| r.streak = 3);
        // No carregamento: a ordem do cliente.
        let ids = |v: &View| v.rows.iter().map(|r| r.champion_id).collect::<Vec<_>>();
        assert_eq!(ids(&s.view(None, &alias).unwrap()), vec![99, 64]);
        let mut game = Game {
            time: 1.0,
            map: 11,
            mode: "CLASSIC".into(),
            gold: 0.0,
            ability_ids: Vec::new(),
            players: vec![
                player("Lux", "MIDDLE", Team::Chaos, false),
                player("Leesin", "JUNGLE", Team::Chaos, false),
                // O mesmo campeão no seu time (às cegas) não conta.
                player("Lux", "TOP", Team::Order, true),
            ],
            events: Vec::new(),
        };
        let v = s.view(Some((&game, Team::Order)), &alias).unwrap();
        assert_eq!(ids(&v), vec![64, 99]);
        assert_eq!(v.rows[0].streak, 3);
        assert!(!v.rows[1].hidden);
        assert_eq!(s.my_team, Some(Team::Order));
        // Escondido pela API: some tudo, e o que chega depois não aparece.
        game.players[1].hidden = true;
        s.view(Some((&game, Team::Order)), &alias);
        s.row(64, |r| r.streak = 5);
        let v = s.view(None, &alias).unwrap();
        assert!(v.rows[0].hidden);
        assert_eq!(v.rows[0].streak, 0);
    }

    #[test]
    fn nothing_that_identifies_a_player_reaches_the_window() {
        let e = enemies(&session("InProgress"), ME, 0, None).unwrap();
        let view = View {
            rows: e.list.iter().map(Row::new).collect(),
            hidden: e.hidden,
        };
        let json = serde_json::to_string(&view).unwrap();
        for id in [ME, A, B, HIDDEN] {
            assert!(!json.contains(id), "{json}");
        }
        assert!(Scouting::default().view(None, &|_| None).is_none());
        assert_eq!(preview().rows.len(), 5);
    }
}
