//! A tela inicial (`Home`), você contra o próximo elo (`Compare`) e as suas médias (`Usual`), a
//! partir das partidas guardadas no `profile.json` (`profile.rs`).

use super::{
    Account, ClientSeason, Detail, Ladder, Line, LpChange, MIN_AVERAGE, RECENT, RankPoint, SHOWN,
    SeasonEnd,
};
use crate::lola::averages::{Averages, Reference, Stat, next_tier};
use serde::Serialize;
use std::collections::BTreeMap;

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
    pub seasons: Vec<SeasonEnd>,
    pub current_season: i64,
    pub season: ClientSeason,
    /// Partidas guardadas com o aviso de PDL, para a tela do elo (todas, não só as `SHOWN`).
    pub lp_games: Vec<LpGame>,
    /// Pontos da partida que se repetem nas suas últimas partidas do Rift.
    pub recurring: Vec<crate::review::Habit>,
    /// A regra ativa para a próxima partida, na rota mais jogada nas 20 últimas do Rift, e em quantas
    /// das partidas desde que ela é a ativa ela foi cumprida (`history::next_rule`, a mesma conta do
    /// "Seu plano").
    pub rule: Option<crate::history::PlanRule>,
}

/// Uma ranqueada com o aviso de PDL: um ponto da evolução.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LpGame {
    /// Quando acabou (ms).
    pub t: i64,
    pub queue: i64,
    pub champion: i64,
    pub win: bool,
    pub lp: LpChange,
}

impl Home {
    pub fn of(a: &Account) -> Self {
        let lp_games = a
            .games
            .iter()
            .filter(|g| g.ladder().is_some() && !g.remake)
            .filter_map(|g| {
                let lp = g.lp.clone().filter(|lp| !lp.tier.is_empty())?;
                Some(LpGame {
                    t: g.created + g.duration * 1000,
                    queue: g.queue,
                    champion: g.champion,
                    win: g.win,
                    lp,
                })
            })
            .collect();
        Self {
            name: a.name.clone(),
            tag: a.tag.clone(),
            icon: a.icon,
            level: a.level,
            ranks: a.ranks.clone(),
            games: a
                .games
                .iter()
                .take(SHOWN)
                .map(|g| {
                    // As mortes de cada partida são do plano da seleção: a inicial não usa.
                    let mut g = g.clone();
                    if let Some(f) = g.facts_mut() {
                        f.deaths_log = None;
                    }
                    g
                })
                .collect(),
            seasons: a.seasons.clone(),
            current_season: a.current_season,
            season: a.season.clone(),
            lp_games,
            recurring: crate::review::recurring(&a.games),
            rule: crate::history::next_rule(&a.games, crate::history::rule_lane(None, &a.games)),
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
            .filter(|g| g.ladder() == Some(ladder) && g.counts_with_lane())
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
    pub(crate) fn of(list: &[&Line], minutes: f64) -> Self {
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
