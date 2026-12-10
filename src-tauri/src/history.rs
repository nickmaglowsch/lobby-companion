//! "Seu plano" na seleção (pedido do usuário em 2026-12-10): antes da partida, o que o **seu**
//! histórico diz, para não repetir os mesmos erros. Das suas partidas do Summoner's Rift guardadas no
//! `profile.json` com as mortes (`Facts::deaths_log`): os hábitos da análise (`review::habits`, as
//! mesmas regras e cortes) e os que você corrigiu, a janela de tempo e o lugar do mapa onde você
//! mais morre, o tipo de morte evitável mais comum e o seu V–D com o campeão na rota.
//!
//! Só estatística sobre as suas partidas (nada de LLM, nada de outros jogadores, nada de nota,
//! ranking ou MMR). Funções puras: `career::history_plan` só junta o portão, a rota e o campeão.

use crate::game::{RIFT_MAP, Zone};
use crate::profile::Line;
use crate::progress::{DeathFact, FACTS_V};
use crate::review::{self, DeathKind, DeathTag, HABIT_GAMES, Habit};
use crate::scout::LANES;
use serde::Serialize;

/// Partidas para haver plano e para ficar só na rota pedida: com menos, uma partida ruim sozinha
/// já vira "hábito" e a rota se mistura com as outras (a janela mostra a linha neutra).
pub const MIN_GAMES: usize = 5;
/// Mortes antes deste tempo (s) são da fase de rotas (o `EARLY` da análise).
const EARLY: i64 = 15 * 60;
/// Janela de risco: 2 min, andando de 30 s em 30 s. Mais curta pega poucas mortes; mais longa não
/// diz mais em que momento tomar cuidado.
const RISK_SPAN: i64 = 120;
const RISK_STEP: i64 = 30;
/// Só com mortes cedo o bastante para haver padrão, e a janela com pelo menos 3 delas e 25% do
/// total: o dobro do que teria cada janela com as mortes espalhadas (8 janelas de 2 min nos 15,
/// uns 12%). Com 40% (o corte de antes) nada aparecia nas partidas reais do usuário (2026-12-10:
/// 8 das 29 mortes cedo entre 11:30 e 13:30, 28%).
const RISK_MIN_EARLY: usize = 5;
const RISK_MIN: usize = 3;
const RISK_PCT: usize = 25;
/// Lugar do mapa: pelo menos 3 mortes e 25% delas, o dobro das zonas espalhadas (são 8, uns 12%
/// cada). Com 35% o rio de um caçador, 34 de 123 mortes (28%), não aparecia (2026-12-10).
const HOTSPOT_MIN: usize = 3;
const HOTSPOT_PCT: usize = 25;
/// Tipo de morte evitável mais comum **entre as evitáveis** (escaramuça, luta de time e execução
/// não entram): pelo menos 3 e 40% delas (são 3 tipos: espalhadas, uns 33%). Contra todas as mortes
/// quase nunca aparecia: num caçador, luta de time e escaramuça são 3/4 das mortes (2026-12-10).
const CAUSE_MIN: usize = 3;
const CAUSE_PCT: usize = 40;
/// Causa (etiqueta) mais comum das mortes: pelo menos 3 e 20% das mortes etiquetadas. São 6 causas
/// e uma morte pode ter várias ou nenhuma: nas 217 mortes do usuário (2026-12-10) cada causa ficou,
/// em média, em uns 15% delas, e a mais comum das 20 partidas na selva em 22% (com 25% o bloco não
/// aparecia). Calibrado com um jogador só.
const TAG_MIN: usize = 3;
const TAG_PCT: usize = 20;
/// As mortes que dava para evitar (`review::DeathKind`), na ordem de desempate.
const AVOIDABLE: [DeathKind; 3] = [DeathKind::Solo, DeathKind::Ganked, DeathKind::Caught];
/// Zonas na ordem de desempate (a da declaração de `Zone`).
const ZONES: [Zone; 8] = [
    Zone::Top,
    Zone::Middle,
    Zone::Bottom,
    Zone::River,
    Zone::AllyJungle,
    Zone::EnemyJungle,
    Zone::AllyBase,
    Zone::EnemyBase,
];

/// Um hábito da análise que se repete (`fixed` = era hábito nas 20 anteriores e não é mais; aí
/// `games`/`total` são os das partidas de agora).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlanHabit {
    pub id: &'static str,
    pub games: usize,
    pub total: usize,
    pub fixed: bool,
}

/// Uma parte das suas mortes: `n` de `total`.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlanShare<K> {
    pub key: K,
    pub n: usize,
    pub total: usize,
}

/// Onde se concentram as mortes antes dos 15 min: de `from` a `to` (s), `deaths` das `early`.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RiskWindow {
    pub from: i64,
    pub to: i64,
    pub deaths: usize,
    pub early: usize,
}

/// Você com o campeão (na rota do plano), em todas as partidas guardadas do Rift.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChampionRecord {
    pub id: i64,
    pub games: usize,
    pub wins: usize,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HistoryPlan {
    /// Rota das partidas usadas (`LANES`); `None` = todas.
    pub lane: Option<&'static str>,
    /// Partidas usadas (as mais novas com as mortes, até `HABIT_GAMES`) e as mortes nelas.
    pub games: usize,
    pub deaths: usize,
    pub habits: Vec<PlanHabit>,
    pub risk_window: Option<RiskWindow>,
    pub hotspot: Option<PlanShare<Zone>>,
    /// O tipo evitável mais comum, entre as evitáveis (`total` = elas).
    pub cause: Option<PlanShare<DeathKind>>,
    /// A causa (`DeathTag`) mais comum nas mortes das partidas usadas com as causas
    /// (`Facts::v` ≥ `FACTS_V`); `total` = as mortes dessas partidas.
    pub tag: Option<PlanShare<DeathTag>>,
    pub champion: Option<ChampionRecord>,
}

fn deaths_of(l: &Line) -> Option<&[DeathFact]> {
    l.detail.as_ref()?.facts.as_ref()?.deaths_log.as_deref()
}

/// Partida que conta: Rift, sem refeita.
fn counts(l: &Line) -> bool {
    l.map == RIFT_MAP && !l.remake
}

/// `n` é pelo menos `pct`% de `total`.
fn share(n: usize, total: usize, pct: usize) -> bool {
    n * 100 >= total * pct
}

/// O plano das suas partidas `lines` (da mais nova para a mais velha, como no `profile.json`), para
/// a rota `lane` (índice em `LANES`; `None` = desconhecida) e o campeão `champion` (0 = nenhum).
pub fn plan(lines: &[Line], lane: Option<usize>, champion: i64) -> HistoryPlan {
    let all: Vec<&Line> = lines
        .iter()
        .filter(|l| counts(l) && deaths_of(l).is_some())
        .collect();
    let wanted = lane.and_then(|i| LANES.get(i)).copied();
    let in_lane: Vec<&Line> = wanted.map_or_else(Vec::new, |name| {
        all.iter().copied().filter(|l| l.lane == name).collect()
    });
    let (lane, chosen) = if in_lane.len() >= MIN_GAMES {
        (wanted, in_lane)
    } else {
        (None, all)
    };
    let recent = &chosen[..chosen.len().min(HABIT_GAMES)];
    let before = &chosen[recent.len()..chosen.len().min(2 * HABIT_GAMES)];
    let deaths: Vec<&DeathFact> = recent
        .iter()
        .filter_map(|l| deaths_of(l))
        .flatten()
        .collect();
    let mut out = HistoryPlan {
        lane,
        games: recent.len(),
        deaths: deaths.len(),
        champion: record(lines, lane, champion),
        ..Default::default()
    };
    if recent.len() < MIN_GAMES {
        return out;
    }
    out.habits = habits(recent, before);
    out.risk_window = risk_window(&deaths);
    out.hotspot = most(&ZONES, &deaths, |d| d.zone, HOTSPOT_MIN, HOTSPOT_PCT);
    out.cause = cause(&deaths);
    out.tag = tag(recent);
    out
}

/// A causa mais comum nas mortes das partidas com as causas (`FACTS_V`): pelo menos `TAG_MIN` e
/// `TAG_PCT`% dessas mortes; empate, a ordem de `DeathTag`.
fn tag(recent: &[&Line]) -> Option<PlanShare<DeathTag>> {
    let deaths: Vec<&DeathFact> = recent
        .iter()
        .filter(|l| {
            l.detail
                .as_ref()
                .and_then(|d| d.facts.as_ref())
                .is_some_and(|f| f.v >= FACTS_V)
        })
        .filter_map(|l| deaths_of(l))
        .flatten()
        .collect();
    let mut best: Option<(DeathTag, usize)> = None;
    for k in DeathTag::ALL {
        let n = deaths.iter().filter(|d| d.tags.contains(&k)).count();
        if best.is_none_or(|(_, b)| n > b) {
            best = Some((k, n));
        }
    }
    let (key, n) = best?;
    (n >= TAG_MIN && share(n, deaths.len(), TAG_PCT)).then_some(PlanShare {
        key,
        n,
        total: deaths.len(),
    })
}

/// O tipo de morte evitável mais comum, contado entre as evitáveis (`total` = elas).
fn cause(deaths: &[&DeathFact]) -> Option<PlanShare<DeathKind>> {
    let avoidable: Vec<&DeathFact> = deaths
        .iter()
        .copied()
        .filter(|d| AVOIDABLE.contains(&d.kind))
        .collect();
    most(&AVOIDABLE, &avoidable, |d| d.kind, CAUSE_MIN, CAUSE_PCT)
}

/// Os hábitos de agora (do mais frequente para o menos) e depois os corrigidos: hábito nas 20
/// anteriores que não é mais, desde que a regra valha em `MIN_GAMES` partidas de agora (sem isso não
/// se sabe se corrigiu).
fn habits(recent: &[&Line], before: &[&Line]) -> Vec<PlanHabit> {
    let now = review::habits(recent.iter().copied());
    let tally = review::tally(recent.iter().copied());
    let fixed = review::habits(before.iter().copied())
        .into_iter()
        .filter(|h| !now.iter().any(|n| n.id == h.id))
        .filter_map(|h| tally.iter().find(|t| t.id == h.id && t.total >= MIN_GAMES))
        .map(|t| (t, true));
    now.iter()
        .map(|h| (h, false))
        .chain(fixed)
        .map(|(h, fixed): (&Habit, bool)| PlanHabit {
            id: h.id,
            games: h.games,
            total: h.total,
            fixed,
        })
        .collect()
}

/// A janela de `RISK_SPAN` s (passo de `RISK_STEP`) com mais mortes antes dos 15 min; empate, a
/// mais cedo.
fn risk_window(deaths: &[&DeathFact]) -> Option<RiskWindow> {
    let early: Vec<i64> = deaths.iter().map(|d| d.t).filter(|t| *t < EARLY).collect();
    if early.len() < RISK_MIN_EARLY {
        return None;
    }
    let mut best: Option<(i64, usize)> = None;
    for from in (0..=EARLY - RISK_SPAN).step_by(RISK_STEP as usize) {
        let n = early
            .iter()
            .filter(|t| (from..from + RISK_SPAN).contains(*t))
            .count();
        if best.is_none_or(|(_, b)| n > b) {
            best = Some((from, n));
        }
    }
    let (from, n) = best?;
    (n >= RISK_MIN && share(n, early.len(), RISK_PCT)).then_some(RiskWindow {
        from,
        to: from + RISK_SPAN,
        deaths: n,
        early: early.len(),
    })
}

/// Entre `keys` (na ordem de desempate), a mais comum nas mortes; só com `min` e `pct`% de todas.
fn most<K: Copy + PartialEq>(
    keys: &[K],
    deaths: &[&DeathFact],
    key: impl Fn(&DeathFact) -> K,
    min: usize,
    pct: usize,
) -> Option<PlanShare<K>> {
    let mut best: Option<(K, usize)> = None;
    for &k in keys {
        let n = deaths.iter().filter(|d| key(d) == k).count();
        if best.is_none_or(|(_, b)| n > b) {
            best = Some((k, n));
        }
    }
    let (k, n) = best?;
    (n >= min && share(n, deaths.len(), pct)).then_some(PlanShare {
        key: k,
        n,
        total: deaths.len(),
    })
}

/// Você com `champion` na rota `lane` (`None` = qualquer) em todas as partidas guardadas do Rift
/// (com as mortes ou não). `None` sem campeão ou sem partidas.
fn record(lines: &[Line], lane: Option<&str>, champion: i64) -> Option<ChampionRecord> {
    if champion <= 0 {
        return None;
    }
    let games: Vec<&Line> = lines
        .iter()
        .filter(|l| counts(l) && l.champion == champion)
        .filter(|l| lane.is_none_or(|name| l.lane == name))
        .collect();
    (!games.is_empty()).then(|| ChampionRecord {
        id: champion,
        games: games.len(),
        wins: games.iter().filter(|l| l.win).count(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::Detail;
    use crate::progress::Facts;

    const JUNGLE: usize = 1;

    fn death(t: i64, zone: Zone, kind: DeathKind) -> DeathFact {
        DeathFact {
            t,
            x: 7000,
            y: 7000,
            zone,
            kind,
            allies: 0,
            lost: None,
            tags: vec![],
        }
    }

    /// Uma partida com as causas (`FACTS_V`): uma morte por item de `tags`.
    fn tagged(id: i64, tags: &[&[DeathTag]]) -> Line {
        let log = tags
            .iter()
            .map(|t| DeathFact {
                tags: t.to_vec(),
                ..death(1500, Zone::River, DeathKind::Solo)
            })
            .collect();
        let mut l = game(id, "jungle", log);
        l.detail.as_mut().unwrap().facts.as_mut().unwrap().v = FACTS_V;
        l
    }

    #[test]
    fn most_common_cause_only_from_games_with_the_causes() {
        use DeathTag::{Greedy, Overextended, Revenge};
        // 5 partidas, 10 mortes com as causas: 3 gananciosas (uma também longe demais) e 2 vinganças.
        let mut lines = vec![
            tagged(1, &[&[Greedy], &[Revenge]]),
            tagged(2, &[&[Greedy, Overextended], &[]]),
            tagged(3, &[&[Greedy], &[Revenge]]),
            tagged(4, &[&[], &[]]),
            tagged(5, &[&[], &[]]),
        ];
        let p = plan(&lines, Some(JUNGLE), 0);
        assert_eq!(
            p.tag,
            Some(PlanShare {
                key: Greedy,
                n: 3,
                total: 10
            })
        );
        // Partidas de antes das causas (versão 0) não entram nem no total: com mais 10 mortes delas
        // o resultado é o mesmo.
        lines.push(calm(6, "jungle"));
        let mut old = tagged(7, &[&[Revenge][..]; 9]);
        old.detail.as_mut().unwrap().facts.as_mut().unwrap().v = 0;
        lines.push(old);
        assert_eq!(plan(&lines, Some(JUNGLE), 0).tag, p.tag);
        // Empate: a ordem de `DeathTag` (a vingança vem antes da ganância).
        let tie = vec![
            tagged(1, &[&[Greedy], &[Revenge]]),
            tagged(2, &[&[Greedy], &[Revenge]]),
            tagged(3, &[&[Greedy], &[Revenge]]),
            tagged(4, &[&[]]),
            tagged(5, &[&[]]),
        ];
        assert_eq!(plan(&tie, Some(JUNGLE), 0).tag.unwrap().key, Revenge);
        // Menos de 3, ou menos de 25% das mortes: nada.
        let two = vec![
            tagged(1, &[&[Greedy]]),
            tagged(2, &[&[Greedy]]),
            tagged(3, &[&[]]),
            tagged(4, &[&[]]),
            tagged(5, &[&[]]),
        ];
        assert_eq!(plan(&two, Some(JUNGLE), 0).tag, None);
        let spread = vec![
            tagged(1, &[&[Greedy], &[], &[], &[]]),
            tagged(2, &[&[Greedy], &[], &[], &[]]),
            tagged(3, &[&[Greedy], &[], &[], &[]]),
            tagged(4, &[&[], &[], &[]]),
            tagged(5, &[&[]]),
        ];
        assert_eq!(plan(&spread, Some(JUNGLE), 0).tag, None);
    }

    /// Uma partida do Rift na rota `lane`, com as mortes `log` (números inventados).
    fn game(id: i64, lane: &str, log: Vec<DeathFact>) -> Line {
        let early = log.iter().filter(|d| d.t < EARLY).count() as i64;
        Line {
            id,
            created: 1_000_000 - id,
            map: RIFT_MAP,
            lane: lane.into(),
            champion: 64,
            win: id % 2 == 0,
            deaths: log.len() as i64,
            detail: Some(Detail {
                facts: Some(Facts {
                    deaths: log.len() as i64,
                    deaths15: early,
                    gold_diff15: Some(0.0),
                    cs_diff10: Some(0.0),
                    deaths_log: Some(log),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    fn calm(id: i64, lane: &str) -> Line {
        game(
            id,
            lane,
            vec![death(1500, Zone::River, DeathKind::Teamfight)],
        )
    }

    #[test]
    fn few_games_give_only_the_counts() {
        let lines: Vec<Line> = (1..=4).map(|i| calm(i, "jungle")).collect();
        let p = plan(&lines, Some(JUNGLE), 64);
        assert_eq!((p.lane, p.games, p.deaths), (None, 4, 4));
        assert!(p.habits.is_empty() && p.risk_window.is_none());
        assert!(p.hotspot.is_none() && p.cause.is_none());
        // O campeão vem de todas as partidas, mesmo com poucas.
        assert_eq!(
            p.champion,
            Some(ChampionRecord {
                id: 64,
                games: 4,
                wins: 2
            })
        );
        assert_eq!(plan(&[], None, 64), HistoryPlan::default());
    }

    #[test]
    fn only_rift_games_with_deaths_count() {
        let mut lines: Vec<Line> = (1..=5).map(|i| calm(i, "top")).collect();
        // Refeita, ARAM e fatos de antes das mortes ficam de fora.
        lines.push(Line {
            remake: true,
            ..calm(6, "top")
        });
        lines.push(Line {
            map: 12,
            ..calm(7, "top")
        });
        let mut old = calm(8, "top");
        old.detail
            .as_mut()
            .unwrap()
            .facts
            .as_mut()
            .unwrap()
            .deaths_log = None;
        lines.push(old);
        let p = plan(&lines, Some(0), 0);
        assert_eq!((p.lane, p.games), (Some("top"), 5));
        assert!(p.champion.is_none(), "sem campeão");
    }

    #[test]
    fn the_lane_only_with_enough_games_there() {
        let mut lines: Vec<Line> = (1..=4).map(|i| calm(i, "jungle")).collect();
        lines.extend((5..=10).map(|i| calm(i, "middle")));
        // 4 na selva: usa todas.
        let p = plan(&lines, Some(JUNGLE), 64);
        assert_eq!((p.lane, p.games), (None, 10));
        assert_eq!(p.champion.as_ref().map(|c| c.games), Some(10));
        // 6 no meio: só o meio, e o campeão só no meio.
        let p = plan(&lines, Some(2), 64);
        assert_eq!((p.lane, p.games), (Some("middle"), 6));
        assert_eq!(p.champion.as_ref().map(|c| c.games), Some(6));
        // Sem rota: todas.
        assert_eq!(plan(&lines, None, 0).lane, None);
    }

    #[test]
    fn only_the_newest_twenty() {
        let lines: Vec<Line> = (1..=30).map(|i| calm(i, "top")).collect();
        let p = plan(&lines, Some(0), 64);
        assert_eq!((p.games, p.deaths), (HABIT_GAMES, HABIT_GAMES));
        // O V–D do campeão é de todas.
        assert_eq!(p.champion.as_ref().map(|c| c.games), Some(30));
    }

    #[test]
    fn current_habits_first_then_the_fixed_ones() {
        let early = |n: usize| -> Vec<DeathFact> {
            (0..n)
                .map(|i| death(200 + i as i64 * 60, Zone::Top, DeathKind::Skirmish))
                .collect()
        };
        let gank = || {
            vec![
                death(1000, Zone::River, DeathKind::Caught),
                death(1300, Zone::River, DeathKind::Caught),
            ]
        };
        let mut lines = Vec::new();
        // Agora (as 20 mais novas): pego em 10, morre cedo em 7, sem nada nas outras.
        for i in 1..=20 {
            let mut g = calm(i, "top");
            let f = g.detail.as_mut().unwrap().facts.as_mut().unwrap();
            if i <= 10 {
                f.caught = 2;
                f.deaths_log = Some(gank());
            }
            if i > 13 {
                f.deaths15 = 4;
                f.deaths_log = Some(early(4));
            }
            lines.push(g);
        }
        // Antes (21ª–40ª): ouro aos 15 atrás em 12; pego em 8.
        for i in 21..=40 {
            let mut g = calm(i, "top");
            let f = g.detail.as_mut().unwrap().facts.as_mut().unwrap();
            if i <= 32 {
                f.gold_diff15 = Some(-2500.0);
            }
            if i > 32 {
                f.caught = 2;
            }
            lines.push(g);
        }
        let p = plan(&lines, Some(0), 0);
        let got: Vec<_> = p
            .habits
            .iter()
            .map(|h| (h.id, h.games, h.total, h.fixed))
            .collect();
        assert_eq!(
            got,
            [
                ("caught", 10, 20, false),
                ("earlyDeaths", 7, 20, false),
                // Corrigido: era hábito antes e agora não aparece.
                ("laneGold", 0, 20, true),
            ]
        );
    }

    #[test]
    fn risk_window_needs_a_real_cluster() {
        // 6 mortes cedo: 4 entre 4:00 e 6:00, as outras espalhadas.
        let log = [
            death(250, Zone::Top, DeathKind::Solo),
            death(260, Zone::Top, DeathKind::Solo),
            death(300, Zone::Top, DeathKind::Solo),
            death(355, Zone::Top, DeathKind::Solo),
            death(700, Zone::River, DeathKind::Skirmish),
            death(860, Zone::River, DeathKind::Skirmish),
            death(1500, Zone::River, DeathKind::Teamfight),
        ];
        let deaths: Vec<&DeathFact> = log.iter().collect();
        // 3:30–5:30 tem 250, 260 e 300; 4:00–6:00, as 4 (a de 6:00 já fica de fora).
        assert_eq!(
            risk_window(&deaths),
            Some(RiskWindow {
                from: 240,
                to: 360,
                deaths: 4,
                early: 6
            })
        );
        // Empate: a mais cedo.
        let tie = [
            death(10, Zone::Top, DeathKind::Solo),
            death(20, Zone::Top, DeathKind::Solo),
            death(30, Zone::Top, DeathKind::Solo),
            death(600, Zone::Top, DeathKind::Solo),
            death(610, Zone::Top, DeathKind::Solo),
            death(620, Zone::Top, DeathKind::Solo),
        ];
        let w = risk_window(&tie.iter().collect::<Vec<_>>()).unwrap();
        assert_eq!((w.from, w.deaths), (0, 3));
        // Menos de 5 mortes cedo: nada.
        assert_eq!(risk_window(&deaths[..4]), None);
        // Espalhadas (menos de 25% numa janela): nada.
        let spread: Vec<DeathFact> = (0..10)
            .map(|i| death(i * 90, Zone::Top, DeathKind::Solo))
            .collect();
        assert_eq!(risk_window(&spread.iter().collect::<Vec<_>>()), None);
    }

    #[test]
    fn hotspot_and_cause_need_a_share_of_all_deaths() {
        let mut lines: Vec<Line> = (1..=5).map(|i| calm(i, "top")).collect();
        // 4 mortes no rio (as das partidas calmas) e 4 emboscadas na selva aliada.
        let ganks: Vec<DeathFact> = (0..4)
            .map(|i| death(300 + i * 200, Zone::AllyJungle, DeathKind::Ganked))
            .collect();
        lines[0] = game(1, "top", ganks);
        let p = plan(&lines, Some(0), 0);
        assert_eq!(p.deaths, 8);
        // Rio e selva aliada empatam com 4 de 8 (50% ≥ 25%): vence a ordem de `Zone`, o rio.
        // Emboscada: 4 das 4 evitáveis; luta de time não entra.
        assert_eq!(
            p.hotspot,
            Some(PlanShare {
                key: Zone::River,
                n: 4,
                total: 8
            })
        );
        assert_eq!(
            p.cause,
            Some(PlanShare {
                key: DeathKind::Ganked,
                n: 4,
                total: 4
            })
        );
        // Menos de 3 do mesmo tipo: nada.
        let few: Vec<DeathFact> = (0..2)
            .map(|i| death(300 + i * 200, Zone::Top, DeathKind::Solo))
            .collect();
        let deaths: Vec<&DeathFact> = few.iter().collect();
        assert!(cause(&deaths).is_none());
        assert!(most(&ZONES, &deaths, |d| d.zone, HOTSPOT_MIN, HOTSPOT_PCT).is_none());
        // Entre as evitáveis: 4 pegos de 10 evitáveis = 40% (vale), mesmo com 30 lutas de time.
        let mut list: Vec<DeathFact> = (0..4)
            .map(|i| death(i, Zone::River, DeathKind::Caught))
            .collect();
        list.extend((0..3).map(|i| death(i, Zone::Top, DeathKind::Solo)));
        list.extend((0..3).map(|i| death(i, Zone::Top, DeathKind::Ganked)));
        list.extend((0..30).map(|i| death(i, Zone::River, DeathKind::Teamfight)));
        let deaths: Vec<&DeathFact> = list.iter().collect();
        assert_eq!(
            cause(&deaths),
            Some(PlanShare {
                key: DeathKind::Caught,
                n: 4,
                total: 10
            })
        );
        // Mais uma solo: 4 de 11 (36%), nada.
        list.push(death(1, Zone::Top, DeathKind::Solo));
        let deaths: Vec<&DeathFact> = list.iter().collect();
        assert!(cause(&deaths).is_none());
    }

    #[test]
    fn serializes_with_the_window_names() {
        let lines: Vec<Line> = (1..=5).map(|i| calm(i, "jungle")).collect();
        let v = serde_json::to_value(plan(&lines, Some(JUNGLE), 64)).unwrap();
        for k in [
            "lane",
            "games",
            "deaths",
            "habits",
            "riskWindow",
            "hotspot",
            "cause",
            "champion",
        ] {
            assert!(v.get(k).is_some(), "{k}");
        }
        assert_eq!(v["lane"], "jungle");
        assert_eq!(v["hotspot"]["key"], "river");
        let z = serde_json::to_value(Zone::AllyJungle).unwrap();
        assert_eq!(z, "allyJungle");
    }
}
