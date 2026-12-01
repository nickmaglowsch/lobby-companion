//! Tela inicial: o seu elo na solo e na flex ao longo do tempo, o seu histórico e como você se
//! compara com o próximo elo.
//!
//! O cliente só diz o elo de agora e as 20 últimas partidas: a evolução é a que o app vai
//! guardando em `profile.json` (ao lado de `settings.json`), por conta. A chave da conta é um resumo
//! do seu PUUID (o PUUID não é gravado). Só entram dados seus: das outras pessoas da partida fica no
//! máximo o campeão do oponente de rota.

use crate::game::{FLEX_QUEUE, Game, Player, RIFT_MAP, SOLO_QUEUE, is_remake, lane_name, player};
use crate::lola::averages::{Averages, Reference, Stat, next_tier};
use crate::scout::{Rank, int, rank, text};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;

pub const VERSION: u32 = 1;
/// Limites do arquivo (as mais velhas saem).
const MAX_GAMES: usize = 1500;
const MAX_POINTS: usize = 4000;
/// Partidas na tela inicial e nas contas de "como você joga".
const SHOWN: usize = 200;
pub const RECENT: usize = 20;
/// Com menos partidas que isto não há média sua.
const MIN_AVERAGE: usize = 5;

/// Fila ranqueada: "solo" ou "flex".
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Ladder {
    Solo,
    Flex,
}

impl Ladder {
    pub const ALL: [Self; 2] = [Self::Solo, Self::Flex];
    pub fn of_queue(queue: i64) -> Option<Self> {
        match queue {
            SOLO_QUEUE => Some(Self::Solo),
            FLEX_QUEUE => Some(Self::Flex),
            _ => None,
        }
    }
    pub fn queue_type(self) -> &'static str {
        match self {
            Self::Solo => "RANKED_SOLO_5x5",
            Self::Flex => "RANKED_FLEX_SR",
        }
    }
}

/// Elo como número: 100 por divisão, 400 por elo; do Mestre para cima, só o PDL continua.
pub fn points(r: &Rank) -> i64 {
    const TIERS: [&str; 8] = [
        "IRON", "BRONZE", "SILVER", "GOLD", "PLATINUM", "EMERALD", "DIAMOND", "MASTER",
    ];
    let tier = TIERS.iter().position(|t| *t == r.tier).unwrap_or(7) as i64;
    let division = if tier < 7 {
        i64::from(4 - r.division.clamp(1, 4))
    } else {
        0
    };
    tier * 400 + division * 100 + r.lp
}

/// Um elo lido do cliente.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct RankPoint {
    /// Milissegundos desde 1970.
    pub t: i64,
    pub rank: Rank,
    /// Elo como número (`points`).
    pub points: i64,
}

/// O que a partida valeu (aviso de PDL do cliente no fim dela).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct LpChange {
    pub delta: i64,
    pub tier: String,
    pub division: u8,
    pub lp: i64,
}

/// O que só o detalhe e a timeline da partida dão.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Detail {
    /// Participação em abates e parte do dano do time (0 a 1).
    pub kp: f64,
    pub damage_share: f64,
    /// Campeão do oponente de rota (0 = não há).
    pub opponent: i64,
    pub cs10: Option<i64>,
    /// Contra o oponente de rota.
    pub gold_diff15: Option<i64>,
    pub cs_diff10: Option<i64>,
}

/// Uma partida sua.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Line {
    pub id: i64,
    pub created: i64,
    pub queue: i64,
    pub map: i64,
    pub duration: i64,
    pub patch: String,
    pub remake: bool,
    pub win: bool,
    pub champion: i64,
    /// Vazia fora do Summoner's Rift.
    pub lane: String,
    pub pid: i64,
    pub team: i64,
    pub kills: i64,
    pub deaths: i64,
    pub assists: i64,
    pub cs: i64,
    pub gold: i64,
    pub damage: i64,
    pub taken: i64,
    pub vision: i64,
    pub level: i64,
    pub items: Vec<i64>,
    pub spells: Vec<i64>,
    pub keystone: i64,
    pub sub_style: i64,
    pub lp: Option<LpChange>,
    pub detail: Option<Detail>,
}

impl Line {
    fn new(id: i64, p: &Player) -> Self {
        Self {
            id,
            win: p.win,
            champion: p.champion,
            pid: p.pid,
            team: p.team,
            kills: p.kills,
            deaths: p.deaths,
            assists: p.assists,
            cs: p.cs,
            gold: p.gold,
            damage: p.damage,
            taken: p.taken,
            vision: p.vision,
            level: p.level,
            items: p.items.to_vec(),
            spells: p.spells.to_vec(),
            keystone: p.keystone,
            sub_style: p.sub_style,
            lane: lane_name(p.lane).into(),
            ..Default::default()
        }
    }

    /// Do detalhe da partida (com a timeline, se veio).
    pub fn from_game(g: &Game, me: usize) -> Self {
        let p = &g.players[me];
        let team = |f: fn(&Player) -> i64| -> i64 {
            g.players
                .iter()
                .filter(|x| x.team == p.team)
                .map(f)
                .sum::<i64>()
                .max(1)
        };
        let foe = g.opponent(me);
        let at = |minute: i64, f: fn(&crate::game::Spot) -> i64| {
            let spots = &g.frame_at(minute)?.spots;
            Some((f(&spots[me]), foe.map(|i| f(&spots[me]) - f(&spots[i]))))
        };
        let cs10 = at(10, |s| s.cs);
        Self {
            created: g.created,
            queue: g.queue,
            map: g.map,
            duration: g.duration,
            patch: g.patch.clone(),
            remake: g.remake,
            detail: Some(Detail {
                kp: (p.kills + p.assists) as f64 / team(|x| x.kills) as f64,
                damage_share: p.damage as f64 / team(|x| x.damage) as f64,
                opponent: foe.map_or(0, |i| g.players[i].champion),
                cs10: cs10.map(|x| x.0),
                cs_diff10: cs10.and_then(|x| x.1),
                gold_diff15: at(15, |s| s.gold).and_then(|x| x.1),
            }),
            ..Self::new(g.id, p)
        }
    }

    /// Total seu na partida.
    pub fn total(&self, stat: Stat) -> f64 {
        let n = match stat {
            Stat::Cs => self.cs,
            Stat::Gold => self.gold,
            Stat::Damage => self.damage,
            Stat::Takedowns => self.kills + self.assists,
            Stat::Deaths => self.deaths,
            Stat::Vision => self.vision,
        };
        n as f64
    }

    pub fn minutes(&self) -> f64 {
        (self.duration as f64 / 60.0).max(1.0)
    }

    pub fn ladder(&self) -> Option<Ladder> {
        Ladder::of_queue(self.queue)
    }

    pub fn rift(&self) -> bool {
        self.map == RIFT_MAP && !self.lane.is_empty()
    }
}

/// As suas partidas de `/lol-match-history/v1/products/lol/current-summoner/matches` (cada uma traz
/// só você). Treino e outras personalizadas ficam de fora.
pub fn parse_history(v: &Value) -> Vec<Line> {
    let games = &v["games"];
    if int(games, "gameIndexBegin") > 0 {
        return Vec::new();
    }
    games["games"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|g| {
            let [p] = g.get("participants")?.as_array()?.as_slice() else {
                return None;
            };
            let mut me = player(p);
            let (id, map) = (int(g, "gameId"), int(g, "mapId"));
            if id <= 0 || me.champion <= 0 || text(g, "gameType") == "CUSTOM_GAME" {
                return None;
            }
            if map != RIFT_MAP {
                me.lane = None;
            }
            Some(Line {
                created: int(g, "gameCreation"),
                queue: int(g, "queueId"),
                map,
                duration: int(g, "gameDuration"),
                patch: crate::game::patch(text(g, "gameVersion")),
                remake: is_remake(g, &p["stats"]),
                ..Line::new(id, &me)
            })
        })
        .collect()
}

/// Uma conta.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Account {
    pub name: String,
    pub tag: String,
    pub icon: i64,
    pub level: i64,
    /// Elo lido por fila, do mais velho para o mais novo (só quando muda).
    pub ranks: BTreeMap<Ladder, Vec<RankPoint>>,
    /// Da mais nova para a mais velha.
    pub games: Vec<Line>,
}

impl Account {
    /// Guarda o elo lido agora, se mudou desde o último.
    pub fn record_rank(&mut self, ladder: Ladder, r: &Rank, t: i64) -> bool {
        let list = self.ranks.entry(ladder).or_default();
        if list.last().is_some_and(|p| p.rank == *r) {
            return false;
        }
        list.push(RankPoint {
            t,
            points: points(r),
            rank: r.clone(),
        });
        let extra = list.len().saturating_sub(MAX_POINTS);
        list.drain(..extra);
        true
    }

    /// Junta registros de fora (o `lp_histories` do OP.GG) à evolução guardada: entram os que
    /// não estão lá, na ordem do tempo, e elos iguais seguidos viram um só (fica o que tem vitórias
    /// e derrotas, que é o lido do cliente). O último continua sendo o do cliente, se é o mais novo.
    pub fn import_ranks(&mut self, ladder: Ladder, found: &[(i64, Rank)]) -> bool {
        let list = self.ranks.entry(ladder).or_default();
        let before = list.clone();
        for (t, r) in found {
            if !list.iter().any(|p| p.t == *t) {
                list.push(RankPoint {
                    t: *t,
                    points: points(r),
                    rank: r.clone(),
                });
            }
        }
        list.sort_by_key(|p| p.t);
        let same = |a: &Rank, b: &Rank| (&a.tier, a.division, a.lp) == (&b.tier, b.division, b.lp);
        let known = |r: &Rank| r.wins + r.losses > 0;
        let mut out: Vec<RankPoint> = Vec::with_capacity(list.len());
        for p in list.drain(..) {
            match out.last_mut() {
                Some(last) if same(&last.rank, &p.rank) => {
                    if known(&p.rank) && !known(&last.rank) {
                        last.rank = p.rank;
                    }
                }
                _ => out.push(p),
            }
        }
        let extra = out.len().saturating_sub(MAX_POINTS);
        out.drain(..extra);
        *list = out;
        *list != before
    }

    pub fn rank(&self, ladder: Ladder) -> Option<&Rank> {
        Some(&self.ranks.get(&ladder)?.last()?.rank)
    }

    /// Junta uma partida lida do cliente sem perder o que já se sabia dela.
    pub fn merge(&mut self, mut line: Line) -> bool {
        match self.games.iter_mut().find(|g| g.id == line.id) {
            Some(old) => {
                line.lp = line.lp.or_else(|| old.lp.clone());
                // O histórico do cliente não tem o detalhe, e a lane dele é um palpite.
                if line.detail.is_none() && old.detail.is_some() {
                    line.detail.clone_from(&old.detail);
                    line.lane.clone_from(&old.lane);
                }
                let changed = *old != line;
                *old = line;
                changed
            }
            None => {
                self.games.push(line);
                self.games.sort_by_key(|g| std::cmp::Reverse(g.created));
                self.games.truncate(MAX_GAMES);
                true
            }
        }
    }

    pub fn line(&self, id: i64) -> Option<&Line> {
        self.games.iter().find(|g| g.id == id)
    }

    /// Elo que vale para a partida: o da fila dela; nas outras filas, o da solo e depois o da flex.
    pub fn tier_for(&self, queue: i64) -> &str {
        let order = match Ladder::of_queue(queue) {
            Some(Ladder::Flex) => [Ladder::Flex, Ladder::Solo],
            _ => [Ladder::Solo, Ladder::Flex],
        };
        order
            .into_iter()
            .find_map(|l| self.rank(l))
            .map_or("", |r| r.tier.as_str())
    }

    /// As suas médias nas partidas recentes parecidas com `like` (mesma lane; fora do Rift, mesmo
    /// mapa), sem ela, levadas para a duração dela. `None` = poucas partidas.
    pub fn usual(&self, like: &Line) -> Option<Usual> {
        let list: Vec<&Line> = self
            .games
            .iter()
            .filter(|g| g.id != like.id && !g.remake && g.map == like.map && g.lane == like.lane)
            .take(RECENT)
            .collect();
        (list.len() >= MIN_AVERAGE).then(|| Usual::of(&list, like.minutes()))
    }
}

/// Suas médias: totais numa partida desta duração; participações de 0 a 1.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Usual {
    pub games: usize,
    totals: [f64; STATS.len()],
    pub kp: Option<f64>,
    pub damage_share: Option<f64>,
}

const STATS: [Stat; 6] = [
    Stat::Cs,
    Stat::Gold,
    Stat::Damage,
    Stat::Takedowns,
    Stat::Deaths,
    Stat::Vision,
];

impl Usual {
    fn of(list: &[&Line], minutes: f64) -> Self {
        let details: Vec<&Detail> = list.iter().filter_map(|g| g.detail.as_ref()).collect();
        let mean = |f: fn(&Detail) -> f64| {
            (details.len() >= MIN_AVERAGE)
                .then(|| details.iter().map(|d| f(d)).sum::<f64>() / details.len() as f64)
        };
        Self {
            games: list.len(),
            totals: STATS.map(|s| {
                let sum: f64 = list
                    .iter()
                    .map(|g| s.scale(g.total(s), g.minutes(), minutes))
                    .sum();
                sum / list.len() as f64
            }),
            kp: mean(|d| d.kp),
            damage_share: mean(|d| d.damage_share),
        }
    }

    /// Seu total médio, na duração pedida.
    pub fn expected(&self, stat: Stat) -> f64 {
        self.totals[STATS.iter().position(|s| *s == stat).unwrap_or(0)]
    }
}

/// O arquivo.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Store {
    pub version: u32,
    /// Conta da última conexão (a que aparece com o cliente fechado).
    pub last: String,
    pub accounts: BTreeMap<String, Account>,
}

/// Resumo do seu PUUID (FNV-1a de 64 bits): separa as contas sem gravá-lo.
pub fn account_key(puuid: &str) -> String {
    let hash = puuid.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
        (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
    });
    format!("{hash:016x}")
}

impl Store {
    pub fn load(path: &Path) -> Self {
        let Ok(bytes) = std::fs::read(path) else {
            return Self::default();
        };
        match serde_json::from_slice::<Self>(&bytes) {
            Ok(s) if s.version <= VERSION => s,
            _ => {
                // Estragado ou de uma versão mais nova do app: a próxima gravação não apaga a
                // evolução guardada, que não dá para buscar de novo.
                let _ = std::fs::copy(path, path.with_extension("json.old"));
                Self::default()
            }
        }
    }

    pub fn save(&mut self, path: &Path) -> std::io::Result<()> {
        self.version = VERSION;
        crate::assets::write_atomic(path, &serde_json::to_vec(self).unwrap_or_default())
    }

    pub fn current(&self) -> Option<&Account> {
        self.accounts.get(&self.last)
    }

    pub fn current_mut(&mut self) -> Option<&mut Account> {
        self.accounts.get_mut(&self.last)
    }

    /// Conta logada no cliente (`/lol-summoner/v1/current-summoner`): passa a ser a atual.
    pub fn log_in(&mut self, me: &Value) -> Option<&mut Account> {
        let puuid = text(me, "puuid");
        if puuid.is_empty() {
            return None;
        }
        self.last = account_key(puuid);
        let a = self.accounts.entry(self.last.clone()).or_default();
        a.name = text(me, "gameName").into();
        a.tag = text(me, "tagLine").into();
        a.icon = int(me, "profileIconId");
        a.level = int(me, "summonerLevel");
        Some(a)
    }
}

/// Guarda o elo das duas filas (`/lol-ranked/v1/current-ranked-stats`).
pub fn record_ranks(a: &mut Account, stats: &Value, t: i64) {
    for ladder in Ladder::ALL {
        if let Some(r) = rank(stats, ladder.queue_type()) {
            a.record_rank(ladder, &r, t);
        }
    }
}

/// Aviso de PDL do fim da partida (`/lol-ranked/v1/current-lp-change-notification`), se é o dela.
pub fn parse_lp(v: &Value, game: i64) -> Option<LpChange> {
    if int(v, "gameId") != game || game <= 0 {
        return None;
    }
    let division = match text(v, "division") {
        "I" => 1,
        "II" => 2,
        "III" => 3,
        "IV" => 4,
        _ => 0,
    };
    Some(LpChange {
        delta: int(v, "leaguePointsDelta"),
        tier: text(v, "tier").into(),
        division,
        lp: int(v, "leaguePoints"),
    })
}

/// O que a tela inicial mostra.
#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Home {
    pub name: String,
    pub tag: String,
    pub icon: i64,
    pub level: i64,
    pub ranks: BTreeMap<Ladder, Vec<RankPoint>>,
    pub games: Vec<Line>,
}

impl Home {
    pub fn of(a: &Account) -> Self {
        Self {
            name: a.name.clone(),
            tag: a.tag.clone(),
            icon: a.icon,
            level: a.level,
            ranks: a.ranks.clone(),
            games: a.games.iter().take(SHOWN).cloned().collect(),
        }
    }
}

/// Uma métrica sua contra o próximo elo, nas partidas recentes.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Gap {
    pub id: &'static str,
    /// Suas taxas por minuto e as da referência (mesmos campeões, mesmas partidas).
    pub mine: f64,
    pub reference: f64,
    /// Diferença em fração da referência e o erro padrão dela (pela variação entre as partidas).
    pub diff: f64,
    pub error: f64,
    /// Menos é melhor (mortes).
    pub lower_better: bool,
    /// A diferença passa de 2 erros padrão: dificilmente é só sorte.
    pub sure: bool,
}

/// Você contra o próximo elo numa fila.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Compare {
    /// Elo da referência ("platinum").
    pub tier: String,
    /// Partidas recentes na fila e quantas entraram na conta (as dos campeões com referência).
    pub games: usize,
    pub used: usize,
    pub gaps: Vec<Gap>,
}

/// Métricas comparáveis com o lolalytics.
const METRICS: [(&str, Stat); 5] = [
    ("cs", Stat::Cs),
    ("gold", Stat::Gold),
    ("damage", Stat::Damage),
    ("takedowns", Stat::Takedowns),
    ("deaths", Stat::Deaths),
];

impl Account {
    /// Ranqueadas recentes da fila que valem para a comparação.
    pub fn recent(&self, ladder: Ladder) -> Vec<&Line> {
        self.games
            .iter()
            .filter(|g| g.ladder() == Some(ladder) && !g.remake && g.rift())
            .take(RECENT)
            .collect()
    }

    /// Elo da referência da fila (o próximo).
    pub fn target(&self, ladder: Ladder) -> &'static str {
        next_tier(self.rank(ladder).map_or("", |r| r.tier.as_str()))
    }

    /// `(campeão, lane)` das ranqueadas recentes, dos mais jogados para os menos.
    pub fn combos(&self, ladder: Ladder) -> Vec<(i64, String)> {
        let mut count: BTreeMap<(i64, String), usize> = BTreeMap::new();
        for g in self.recent(ladder) {
            *count.entry((g.champion, g.lane.clone())).or_default() += 1;
        }
        let mut list: Vec<_> = count.into_iter().collect();
        list.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        list.into_iter().map(|(k, _)| k).collect()
    }

    /// Compara as ranqueadas recentes com a referência de cada campeão.
    pub fn compare(&self, ladder: Ladder, refs: &BTreeMap<(i64, String), Reference>) -> Compare {
        let recent = self.recent(ladder);
        let pairs: Vec<(&Line, &Averages)> = recent
            .iter()
            .filter_map(|g| {
                let r = refs.get(&(g.champion, g.lane.clone()))?;
                Some((*g, &r.averages))
            })
            .collect();
        let n = pairs.len() as f64;
        let gaps = if pairs.len() < MIN_AVERAGE {
            Vec::new()
        } else {
            METRICS
                .iter()
                .filter_map(|(id, stat)| {
                    // O que a referência teria feito em cada partida, na duração dela.
                    let expected: Option<Vec<f64>> = pairs
                        .iter()
                        .map(|(g, a)| a.expected(*stat, g.minutes()))
                        .collect();
                    let expected = expected?;
                    let reference: f64 = expected.iter().sum();
                    let mine: f64 = pairs.iter().map(|(g, _)| g.total(*stat)).sum();
                    let minutes: f64 = pairs.iter().map(|(g, _)| g.minutes()).sum();
                    // Razão dos totais, com o erro padrão do estimador de razão.
                    let ratio = mine / reference;
                    let squares: f64 = pairs
                        .iter()
                        .zip(&expected)
                        .map(|((g, _), e)| (g.total(*stat) - ratio * e).powi(2))
                        .sum();
                    let diff = ratio - 1.0;
                    let error = (squares / (n * (n - 1.0))).sqrt() / (reference / n);
                    Some(Gap {
                        id,
                        mine: mine / minutes,
                        reference: reference / minutes,
                        diff,
                        error,
                        lower_better: *stat == Stat::Deaths,
                        sure: diff.abs() > 2.0 * error && diff.abs() >= 0.02,
                    })
                })
                .collect()
        };
        Compare {
            tier: self.target(ladder).into(),
            games: recent.len(),
            used: pairs.len(),
            gaps,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::tests::{details, kill, timeline};
    use serde_json::json;

    fn gold(division: u8, lp: i64) -> Rank {
        Rank {
            tier: "GOLD".into(),
            division,
            lp,
            wins: 10,
            losses: 8,
        }
    }

    fn line(id: i64, win: bool) -> Line {
        Line {
            id,
            created: id,
            queue: SOLO_QUEUE,
            map: RIFT_MAP,
            duration: 1800,
            win,
            champion: 91,
            lane: "jungle".into(),
            kills: 6,
            assists: 6,
            deaths: 6,
            cs: 180,
            gold: 12000,
            damage: 20000,
            ..Default::default()
        }
    }

    #[test]
    fn points_are_continuous() {
        assert_eq!(points(&gold(4, 0)), 1200);
        assert_eq!(points(&gold(1, 99)), 1599);
        let of = |tier: &str, division, lp| {
            points(&Rank {
                tier: tier.into(),
                division,
                lp,
                ..Default::default()
            })
        };
        assert_eq!(of("PLATINUM", 4, 0), 1600);
        assert_eq!(of("DIAMOND", 1, 100), of("MASTER", 0, 0));
        assert_eq!(of("CHALLENGER", 0, 900), 3700);
    }

    #[test]
    fn records_rank_only_when_it_changes() {
        let mut a = Account::default();
        assert!(a.record_rank(Ladder::Solo, &gold(3, 68), 1));
        assert!(!a.record_rank(Ladder::Solo, &gold(3, 68), 2));
        assert!(a.record_rank(Ladder::Solo, &gold(3, 96), 3));
        assert_eq!(a.ranks[&Ladder::Solo].len(), 2);
        assert_eq!(a.target(Ladder::Solo), "platinum");
        assert_eq!(a.target(Ladder::Flex), "silver");
        assert_eq!(a.tier_for(FLEX_QUEUE), "GOLD", "sem flex vale a solo");
    }

    #[test]
    fn imports_the_older_evolution() {
        let mut a = Account::default();
        a.record_rank(Ladder::Solo, &gold(3, 68), 1000);
        let bare = |division, lp| Rank {
            wins: 0,
            losses: 0,
            ..gold(division, lp)
        };
        // Dois registros mais velhos e um igual ao do cliente, um pouco antes dele.
        let found = [(100, bare(4, 10)), (500, bare(3, 20)), (900, bare(3, 68))];
        assert!(a.import_ranks(Ladder::Solo, &found));
        let list = &a.ranks[&Ladder::Solo];
        assert_eq!(
            list.iter().map(|p| p.t).collect::<Vec<_>>(),
            [100, 500, 900]
        );
        assert_eq!(
            list[2].rank,
            gold(3, 68),
            "o igual fica com as vitórias do cliente"
        );
        assert_eq!(a.rank(Ladder::Solo), Some(&gold(3, 68)));
        assert!(!a.import_ranks(Ladder::Solo, &found), "de novo, nada muda");
        // O cliente lê o mesmo elo depois: não vira outro ponto.
        assert!(!a.record_rank(Ladder::Solo, &gold(3, 68), 2000));
    }

    #[test]
    fn history_keeps_only_you() {
        let entry = |id: i64, kind: &str, duration: i64| {
            json!({
                "gameId": id, "gameCreation": id, "queueId": 420, "mapId": 11, "gameType": kind,
                "gameDuration": duration, "gameVersion": "16.23.1", "endOfGameResult": "GameComplete",
                "participantIdentities": [{"player": {"gameName": "Eu", "puuid": "segredo"}}],
                "participants": [{
                    "participantId": 7, "teamId": 200, "championId": 91, "spell1Id": 4, "spell2Id": 11,
                    "stats": {"win": true, "kills": 5, "totalMinionsKilled": 11, "neutralMinionsKilled": 154,
                              "roleBoundItem": 1209, "item0": 2520}
                }]
            })
        };
        let v = json!({"games": {"gameIndexBegin": 0, "games": [
            entry(3, "MATCHED_GAME", 1090), entry(2, "CUSTOM_GAME", 1800), entry(1, "MATCHED_GAME", 100)
        ]}});
        let h = parse_history(&v);
        assert_eq!(h.len(), 2);
        assert_eq!((h[0].cs, h[0].lane.as_str()), (165, "jungle"));
        assert!(h[1].remake && !h[0].remake);
        assert!(!serde_json::to_string(&h).unwrap().contains("segredo"));
        assert!(parse_history(&json!({"games": {"gameIndexBegin": 20, "games": []}})).is_empty());
    }

    #[test]
    fn merge_keeps_what_was_known() {
        let mut a = Account::default();
        let g = Game::parse(&details(), Some(&timeline(vec![kill(300_000, 2, 7, &[])]))).unwrap();
        let full = Line::from_game(&g, 1);
        let d = full.detail.clone().unwrap();
        // 10 de 20 abates do time; 60 CS aos 10, igual ao oponente; 300 de ouro a mais aos 15.
        assert_eq!((d.kp, d.damage_share), (0.5, 0.2));
        assert_eq!((d.cs10, d.cs_diff10), (Some(60), Some(0)));
        assert_eq!((d.gold_diff15, d.opponent), (Some(300), 107));
        assert!(a.merge(Line {
            lp: Some(LpChange {
                delta: 20,
                ..Default::default()
            }),
            ..full.clone()
        }));
        // O histórico do cliente chega depois, sem detalhe e com a lane errada.
        let list = Line {
            detail: None,
            lane: "top".into(),
            ..full.clone()
        };
        assert!(!a.merge(list.clone()));
        let kept = a.line(77).unwrap();
        assert_eq!(
            (kept.lane.as_str(), kept.detail.is_some()),
            ("jungle", true)
        );
        assert_eq!(kept.lp.as_ref().unwrap().delta, 20);
        assert!(!a.merge(list));
    }

    #[test]
    fn newest_first_and_usual_numbers() {
        let mut a = Account::default();
        for i in 1..=6 {
            a.merge(line(i, i % 2 == 0));
        }
        assert_eq!(a.games[0].id, 6);
        let u = a.usual(&line(6, true)).unwrap();
        assert_eq!(
            (u.games, u.expected(Stat::Cs), u.expected(Stat::Gold)),
            (5, 180.0, 12000.0)
        );
        // Numa partida mais curta, o esperado cai mais que o tempo no dano.
        let short = Line {
            duration: 900,
            ..line(9, true)
        };
        assert!(a.usual(&short).unwrap().expected(Stat::Damage) < 7000.0);
        assert_eq!(u.kp, None, "sem o detalhe não há participação");
        let top = Line {
            lane: "top".into(),
            ..line(9, true)
        };
        assert!(a.usual(&top).is_none());
    }

    fn refs() -> BTreeMap<(i64, String), Reference> {
        let averages = Averages {
            n: 5000,
            minutes: 30.0,
            kills: 6.0,
            deaths: 5.0,
            assists: 6.0,
            gold: 12000.0,
            cs: 200.0,
            damage: 20000.0,
            taken: 30000.0,
        };
        let r = Reference {
            tier: "platinum".into(),
            averages,
            page_url: String::new(),
        };
        [((91, "jungle".to_string()), r)].into()
    }

    #[test]
    fn compares_with_the_next_tier() {
        let mut a = Account::default();
        a.record_rank(Ladder::Solo, &gold(3, 0), 1);
        for i in 1..=8 {
            a.merge(line(i, true));
        }
        a.merge(Line {
            champion: 5,
            ..line(20, true)
        });
        a.merge(Line {
            remake: true,
            ..line(21, true)
        });
        assert_eq!(a.combos(Ladder::Solo)[0], (91, "jungle".to_string()));
        let c = a.compare(Ladder::Solo, &refs());
        assert_eq!((c.tier.as_str(), c.games, c.used), ("platinum", 9, 8));
        let gap = |id: &str| c.gaps.iter().find(|g| g.id == id).unwrap();
        // 180 de CS em 30 min contra 200: -10%, igual em todas as partidas (sem variação, é certo).
        assert!((gap("cs").diff + 0.1).abs() < 1e-9 && gap("cs").sure);
        assert!((gap("deaths").diff - 0.2).abs() < 1e-9 && gap("deaths").lower_better);
        assert!(!gap("gold").sure);
        assert!(a.compare(Ladder::Flex, &refs()).gaps.is_empty());
    }

    #[test]
    fn noisy_gaps_are_not_sure() {
        let mut a = Account::default();
        for i in 1..=8 {
            a.merge(Line {
                cs: if i % 2 == 0 { 120 } else { 270 },
                ..line(i, true)
            });
        }
        let c = a.compare(Ladder::Solo, &refs());
        assert!(!c.gaps.iter().find(|g| g.id == "cs").unwrap().sure);
    }

    #[test]
    fn lp_of_the_right_game() {
        let v = json!({"gameId": 77, "leaguePointsDelta": 28, "tier": "GOLD", "division": "III", "leaguePoints": 96});
        let lp = parse_lp(&v, 77).unwrap();
        assert_eq!((lp.delta, lp.division, lp.lp), (28, 3, 96));
        assert!(parse_lp(&v, 78).is_none());
    }

    #[test]
    fn store_by_account_without_puuid() {
        let mut s = Store::default();
        let me = json!({"puuid": "abc-segredo", "gameName": "Eu", "tagLine": "BR1", "profileIconId": 5, "summonerLevel": 30});
        s.log_in(&me).unwrap().merge(line(1, true));
        assert_eq!(s.current().unwrap().games.len(), 1);
        let dir = std::env::temp_dir().join(format!("lc-profile-{}", std::process::id()));
        let path = dir.join("profile.json");
        s.save(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("segredo"));
        let back = Store::load(&path);
        assert_eq!(back.current().unwrap().games, s.current().unwrap().games);
        // Outra conta no mesmo PC não mistura.
        let mut s = back;
        s.log_in(&json!({"puuid": "outra"})).unwrap();
        assert!(s.current().unwrap().games.is_empty());
        assert!(s.log_in(&json!({})).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
