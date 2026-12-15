//! Análise de uma partida terminada: os seus números contra o campeão no próximo elo (lolalytics),
//! contra o oponente de rota e contra as suas próprias médias; a chance de vitória ao longo da
//! partida, as viradas, as suas mortes e o que dava para ter feito melhor.
//!
//! Só estatística (nada de LLM): cada ponto vem de uma regra com corte fixo, abaixo. Nada de nota,
//! ranking ou MMR próprios (proibido pela Riot), e os outros jogadores são só o campeão.
//!
//! Ficaram de fora, de propósito, sinais que não anteciparam resultado pior na calibração do
//! lol-review (2.918 decisões): ouro parado na mochila e vida baixa, por exemplo.

mod deaths;
mod habits;
mod timeline;
mod tips;

pub use deaths::*;
/// Os hábitos do histórico inteiro (`habits`).
pub(crate) use habits::habits as recurring;
pub use habits::*;
pub use timeline::*;
pub use tips::*;

use crate::game::{Game, Kill, Objective, Player, RIFT_MAP, Spot, Zone, lane_name, own_side, zone};
use crate::history::most_common;
use crate::lola::averages::{Reference, Stat};
use crate::profile::{Line, LpChange, Usual};
use crate::progress::Facts;
use crate::scout::{BOTTOM, MIDDLE, SUPPORT, TOP};
use crate::versus;
use crate::winprob::{self, Shift};
use serde::{Deserialize, Serialize};

/// Melhor ou pior que a comparação por esta fração já conta como diferença.
const MARGIN: f64 = 0.12;
/// Quem está a menos que isto (unidades do jogo) de uma morte estava por perto.
const NEAR: f64 = 2500.0;
/// Um objetivo que o inimigo pega até este tempo depois da sua morte (ms).
const AFTER_DEATH: i64 = 60_000;
/// Janela das viradas (ms) e a menor variação da chance de vitória que conta.
const SWING: i64 = 90_000;
const MIN_SWING: f64 = 0.08;
const MAX_TIPS: usize = 5;
const MAX_HIGHLIGHTS: usize = 3;
/// No máximo tantos pontos que falam das mesmas mortes (`TipId::about_deaths`) na lista.
const MAX_DEATH_TIPS: usize = 3;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub champion: i64,
    pub lane: &'static str,
    pub ally: bool,
    pub me: bool,
    pub level: i64,
    pub kills: i64,
    pub deaths: i64,
    pub assists: i64,
    pub cs: i64,
    pub gold: i64,
    pub damage: i64,
    pub vision: i64,
    pub items: Vec<i64>,
    pub spells: [i64; 2],
    pub keystone: i64,
    pub sub_style: i64,
    /// Participação nos abates do time, 0–1.
    pub kp: f64,
    pub taken: i64,
    pub mitigated: i64,
    pub heal: i64,
    pub physical: i64,
    pub magic: i64,
    pub true_damage: i64,
    pub spree: i64,
    pub multi: i64,
    pub cc: i64,
    pub wards: i64,
    pub wards_killed: i64,
    pub control_wards: i64,
    pub gold_spent: i64,
    pub objectives: i64,
    pub turrets: i64,
    pub series: Series,
}

/// Um jogador ao longo da partida: um valor por ponto do gráfico (`Review::points`).
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Series {
    pub gold: Vec<i64>,
    pub cs: Vec<i64>,
    pub level: Vec<i64>,
}

/// Um ponto do gráfico (um por minuto).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Point {
    pub t: i64,
    /// Chance de vitória do seu time (`None` fora do Summoner's Rift).
    pub win: Option<f64>,
    /// Ouro do seu time menos o do outro.
    pub team_gold: i64,
    /// Seu ouro menos o do oponente de rota.
    pub lane_gold: Option<i64>,
    /// CS da média do elo neste ponto (só no Summoner's Rift, com a média): o total da partida
    /// pela forma da curva da rota (`versus::cs_along`); sem rota, a regra por duração.
    pub reference_cs: Option<f64>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Mark {
    pub t: i64,
    pub kind: Objective,
    pub ally: bool,
}

/// Uma virada: a chance de vitória do seu time antes e depois, e o que aconteceu no meio.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Swing {
    pub from: i64,
    pub to: i64,
    pub before: f64,
    pub after: f64,
    pub kills: usize,
    pub deaths: usize,
    pub died: bool,
    pub taken: Vec<Objective>,
    pub lost: Vec<Objective>,
}

/// Objetivos e abates de um time.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Side {
    pub kills: i64,
    pub gold: i64,
    pub towers: usize,
    pub dragons: usize,
    pub barons: usize,
    pub heralds: usize,
    pub grubs: usize,
    pub bans: Vec<i64>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    pub id: i64,
    pub queue: i64,
    pub rift: bool,
    pub created: i64,
    /// Segundos.
    pub duration: i64,
    pub patch: String,
    pub win: bool,
    /// Você no time azul (a base embaixo à esquerda no mapa das mortes).
    pub blue: bool,
    pub champion: i64,
    pub lane: &'static str,
    pub opponent: i64,
    pub lp: Option<LpChange>,
    pub reference: Option<Reference>,
    /// Partidas na sua média (0 = sem média).
    pub usual_games: usize,
    pub metrics: Vec<Metric>,
    pub tips: Vec<Tip>,
    pub highlights: Vec<Tip>,
    pub points: Vec<Point>,
    pub marks: Vec<Mark>,
    pub kills: Vec<i64>,
    pub deaths: Vec<Death>,
    pub swings: Vec<Swing>,
    pub rows: Vec<Row>,
    pub mine: Side,
    pub theirs: Side,
    /// Pontos que se repetem nas suas últimas partidas (`recurring`; a janela marca os que
    /// aparecem também nesta). Preenchido por quem tem o histórico (`career::review`).
    pub recurring: Vec<Habit>,
    /// Um ponto só em destaque, com a regra para a próxima partida (`focus`); `None` sem pontos
    /// a melhorar.
    pub focus: Option<Focus>,
    /// Em derrota no Rift: a fase em que o ouro do time mais caiu (`lost_phase`).
    pub lost_phase: Option<LostPhase>,
    /// Objetivos e lutas sem você (`missed_in`; só no Rift).
    pub missed: Vec<Missed>,
    /// Até 3 momentos para rever no replay (`replay`; só no Rift) e se a partida ficou em aberto
    /// (`close`).
    pub replay: Vec<Moment>,
    pub close: bool,
    /// A regra que você levou para a partida e se ela foi cumprida (`history::game_rule`).
    /// Preenchido por quem tem o histórico (`career::review`), como `recurring`.
    pub rule: Option<crate::history::RuleCheck>,
}

/// Quem é do mesmo time que `me`.
fn ally(g: &Game, me: usize, i: usize) -> bool {
    g.players[i].team == g.players[me].team
}

/// O que mostrar primeiro: o peso da métrica ou, se maior, o da chance de vitória que mexeu; no
/// máximo `MAX_DEATH_TIPS` pontos sobre as mortes; até `max`.
fn top(mut list: Vec<Tip>, max: usize) -> Vec<Tip> {
    let key = |t: &Tip| {
        t.chance
            .map_or(t.weight, |c| t.weight.max(c.abs() * CHANCE_WEIGHT))
    };
    list.sort_by(|a, b| key(b).total_cmp(&key(a)));
    let mut deaths = 0;
    list.retain(|t| {
        let death = t.id.about_deaths();
        deaths += usize::from(death);
        !death || deaths <= MAX_DEATH_TIPS
    });
    list.truncate(max);
    list
}

fn side(g: &Game, team: i64) -> Side {
    let sum = |f: fn(&Player) -> i64| {
        g.players
            .iter()
            .filter(|p| p.team == team)
            .map(f)
            .sum::<i64>()
    };
    let n = |kinds: &[Objective]| {
        g.objectives
            .iter()
            .filter(|o| o.team == team && kinds.contains(&o.kind))
            .count()
    };
    Side {
        kills: sum(|p| p.kills),
        gold: sum(|p| p.gold),
        towers: n(&[Objective::Tower]),
        dragons: n(&[Objective::Dragon, Objective::Elder]),
        barons: n(&[Objective::Baron]),
        heralds: n(&[Objective::Herald]),
        grubs: n(&[Objective::Grubs]),
        bans: g.bans[usize::from(team != 100)].clone(),
    }
}

/// Os pontos a melhorar e os destaques, já na ordem de `top`.
fn pick(
    g: &Game,
    me: usize,
    metrics: &[Metric],
    deaths: &[Death],
    points: &[Point],
) -> (Vec<Tip>, Vec<Tip>) {
    let rift = g.map == RIFT_MAP;
    let (mut tips, mut highlights) = (Vec::new(), Vec::new());
    for m in metrics {
        if !m.id.becomes_tip() {
            continue;
        }
        let Some(mut t) = m.tip() else { continue };
        // As mortes só têm custo como ponto a melhorar.
        if rift && (m.verdict == Some(Verdict::Bad) || m.id == TipId::Cs) {
            price(g, me, deaths, &mut t);
        }
        match m.verdict {
            Some(Verdict::Bad) => tips.push(t),
            Some(Verdict::Good) => highlights.push(t),
            _ => {}
        }
    }
    if rift {
        for (worse, tip) in moments(g, me, deaths, points) {
            if worse { &mut tips } else { &mut highlights }.push(tip);
        }
    }
    (top(tips, MAX_TIPS), top(highlights, MAX_HIGHLIGHTS))
}

/// O que os fatos guardam de uma partida sem a referência do elo nem a sua média (só o oponente e
/// os momentos, `progress::facts`, que não pedem nada ao lolalytics): o foco (a análise aberta troca
/// pela regra que ela mostrou, `career::review`) e, no Rift, a fase da derrota.
pub(crate) struct Plain {
    pub focus: Option<Focus>,
    pub lost_phase: Option<GamePhase>,
}

/// `Plain` de uma partida, com as suas mortes (`deaths`).
pub(crate) fn plain(g: &Game, me: usize, deaths: &[Death]) -> Plain {
    let metrics = metrics(g, me, None, None);
    let points = points(g, me, None);
    let (tips, _) = pick(g, me, &metrics, deaths, &points);
    Plain {
        focus: focus(&tips, deaths),
        lost_phase: (g.map == RIFT_MAP)
            .then(|| lost_phase(&points, g.players[me].win).map(|l| l.phase))
            .flatten(),
    }
}

/// O foco de `plain`.
#[cfg(test)]
pub(crate) fn plain_focus(g: &Game, me: usize, deaths: &[Death]) -> Option<Focus> {
    plain(g, me, deaths).focus
}

/// O que só se calcula no Summoner's Rift (fora dele, tudo vazio).
#[derive(Default)]
struct RiftParts {
    deaths: Vec<Death>,
    swings: Vec<Swing>,
    lost_phase: Option<LostPhase>,
    missed: Vec<Missed>,
    replay: Vec<Moment>,
}

impl RiftParts {
    fn of(g: &Game, me: usize, points: &[Point]) -> Self {
        let fights = fights(g);
        Self {
            deaths: deaths(g, me),
            swings: swings(g, me),
            lost_phase: lost_phase(points, g.players[me].win),
            missed: missed_in(g, me, &fights),
            replay: replay_in(g, me, &fights),
        }
    }
}

impl Row {
    /// O jogador `i` no placar (`me` = você).
    fn of(g: &Game, me: usize, i: usize) -> Self {
        let x = &g.players[i];
        let series = |f: fn(&Spot) -> i64| g.frames.iter().map(|s| f(&s.spots[i])).collect();
        Self {
            champion: x.champion,
            lane: lane_name(x.lane),
            ally: x.team == g.players[me].team,
            me: i == me,
            level: x.level,
            kills: x.kills,
            deaths: x.deaths,
            assists: x.assists,
            cs: x.cs,
            gold: x.gold,
            damage: x.damage,
            vision: x.vision,
            items: x.items.to_vec(),
            spells: x.spells,
            keystone: x.keystone,
            sub_style: x.sub_style,
            kp: g.kill_share(x),
            taken: x.taken,
            mitigated: x.mitigated,
            heal: x.heal,
            physical: x.physical,
            magic: x.magic,
            true_damage: x.true_damage,
            spree: x.spree,
            multi: x.multi,
            cc: x.cc,
            wards: x.wards,
            wards_killed: x.wards_killed,
            control_wards: x.control_wards,
            gold_spent: x.gold_spent,
            objectives: x.objective_damage,
            turrets: x.turret_damage,
            series: Series {
                gold: series(|s| s.gold),
                cs: series(|s| s.cs),
                level: series(|s| s.level),
            },
        }
    }
}

pub fn review(
    g: &Game,
    me: usize,
    line: &Line,
    reference: Option<Reference>,
    usual: Option<&Usual>,
) -> Review {
    let p = &g.players[me];
    let rift = g.map == RIFT_MAP;
    let metrics = metrics(g, me, reference.as_ref(), usual);
    let points = points(g, me, reference.as_ref());
    let parts = if rift {
        RiftParts::of(g, me, &points)
    } else {
        RiftParts::default()
    };
    let (tips, highlights) = pick(g, me, &metrics, &parts.deaths, &points);
    Review {
        id: g.id,
        queue: g.queue,
        rift,
        created: g.created,
        duration: g.duration,
        patch: g.patch.clone(),
        win: p.win,
        blue: p.team == 100,
        champion: p.champion,
        lane: lane_name(p.lane),
        opponent: g.opponent(me).map_or(0, |i| g.players[i].champion),
        lp: line.lp.clone(),
        usual_games: usual.map_or(0, |u| u.games),
        swings: parts.swings,
        marks: g
            .objectives
            .iter()
            .filter(|o| o.kind != Objective::Tower)
            .map(|o| Mark {
                t: o.t,
                kind: o.kind,
                ally: o.team == p.team,
            })
            .collect(),
        kills: g
            .kills
            .iter()
            .filter(|k| k.killer == Some(me) || k.assists.contains(&me))
            .map(|k| k.t)
            .collect(),
        focus: focus(&tips, &parts.deaths),
        lost_phase: parts.lost_phase,
        missed: parts.missed,
        replay: parts.replay,
        close: rift && close(&points),
        rule: None,
        tips,
        highlights,
        mine: side(g, p.team),
        theirs: side(g, 300 - p.team),
        recurring: Vec::new(),
        reference,
        metrics,
        points,
        deaths: parts.deaths,
        rows: (0..g.players.len()).map(|i| Row::of(g, me, i)).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::tests::{details, kill, monster, timeline};
    use crate::lola::averages::Averages;
    use serde_json::json;

    fn reference() -> Reference {
        Reference {
            tier: "platinum".into(),
            averages: Averages {
                n: 5000,
                minutes: 30.0,
                kills: 5.0,
                deaths: 5.0,
                assists: 6.0,
                gold: 12000.0,
                cs: 240.0,
                damage: 12000.0,
                taken: 30000.0,
            },
            page_url: String::new(),
        }
    }

    fn run(events: Vec<serde_json::Value>) -> Review {
        let g = Game::parse(&details(), Some(&timeline(events))).unwrap();
        let line = Line::from_game(&g, 1);
        review(&g, 1, &line, Some(reference()), None)
    }

    fn metric(r: &Review, id: TipId) -> &Metric {
        r.metrics.iter().find(|m| m.id == id).unwrap()
    }

    fn ids(list: &[Tip]) -> Vec<TipId> {
        list.iter().map(|t| t.id).collect()
    }

    #[test]
    fn compares_with_the_reference() {
        let r = run(Vec::new());
        // 180 de CS em 30 min = 6/min contra 8/min; 18 mil de dano contra 12 mil.
        let cs = metric(&r, TipId::Cs);
        assert_eq!((cs.mine, cs.reference), (6.0, Some(8.0)));
        assert_eq!(cs.verdict, Some(Verdict::Bad));
        assert_eq!(metric(&r, TipId::Damage).verdict, Some(Verdict::Good));
        assert_eq!(metric(&r, TipId::Gold).verdict, Some(Verdict::Even));
        // 3 mortes contra 5: passa de uma e meia.
        let deaths = metric(&r, TipId::Deaths);
        assert_eq!(
            (deaths.verdict, deaths.lower_better),
            (Some(Verdict::Good), true)
        );
        assert_eq!(metric(&r, TipId::Kp).opponent, Some(0.5));
        assert_eq!(ids(&r.tips), [TipId::Cs]);
        assert!(ids(&r.highlights).contains(&TipId::Damage));
        assert_eq!(r.tips[0].against, "reference");
        // O foco é o primeiro ponto; não é sobre mortes, a regra é a dele.
        let focus = r.focus.as_ref().unwrap();
        assert_eq!((focus.tip, focus.rule), (TipId::Cs, TipId::Cs.into()));
        assert_eq!((r.champion, r.opponent, r.lane), (102, 107, "jungle"));
        assert_eq!(r.rows.iter().filter(|x| x.me).count(), 1);
        assert_eq!(r.mine.kills, 20);
        assert_eq!((&r.mine.bans, &r.theirs.bans), (&vec![238], &vec![157]));
        // Cada quadro vira um valor da série de cada um, na ordem dos pontos do gráfico.
        let me = r.rows.iter().find(|x| x.me).unwrap();
        assert_eq!((me.kp, me.series.gold.len()), (0.5, r.points.len()));
        assert_eq!((me.series.gold[10], me.series.cs[10]), (4700, 60));
        assert_eq!(me.series.level[10], 6);
    }

    #[test]
    fn one_death_more_is_noise() {
        let m = Metric {
            usual: Some(3.0),
            ..Metric::new(TipId::Deaths, 4.0)
        };
        assert_eq!(m.clone().judge().verdict, Some(Verdict::Even));
        let m = Metric { mine: 5.0, ..m };
        assert_eq!(m.judge().verdict, Some(Verdict::Bad));
        assert_eq!(Metric::new(TipId::Kp, 0.5).judge().verdict, None);
    }

    #[test]
    fn deaths_tell_the_story() {
        let r = run(vec![
            kill(300_000, 7, 2, &[8]),
            kill(500_000, 7, 2, &[6, 8]),
            monster(540_000, 7, "DRAGON"),
            kill(700_000, 9, 2, &[]),
        ]);
        assert_eq!(r.deaths.len(), 3);
        assert_eq!(r.deaths[0].killers, vec![107, 108]);
        assert_eq!(r.deaths[0].zone, Zone::AllyJungle);
        // O aliado 3 está perto (pelas posições), mas ninguém mais morreu em volta: foi emboscada.
        assert!(r.deaths[0].allies >= 1);
        let kinds: Vec<_> = r.deaths.iter().map(|d| d.kind).collect();
        assert_eq!(
            kinds,
            [DeathKind::Ganked, DeathKind::Ganked, DeathKind::Solo]
        );
        assert!(r.deaths[0].caught && !r.deaths[2].caught);
        assert_eq!(r.deaths[1].lost, Some(Objective::Dragon));
        assert_eq!(r.deaths[2].lost, None);
        // Primeiro abate da partida, com assistência, até o nível 6: 300 + 100 + 150.
        assert_eq!(r.deaths[0].loss.kill, 550);
        assert!(r.deaths[2].loss.kill >= 300);
        for d in &r.deaths {
            let l = &d.loss;
            assert_eq!(l.total, l.kill + l.cs_gold + l.tower_gold + l.allies_gold);
            assert!(d.chance < 0.0, "{d:?}");
        }
        // O dragão entregue pesa na chance.
        assert!(r.deaths[1].chance < r.deaths[2].chance);
        let tips = ids(&r.tips);
        assert!(tips.contains(&TipId::EarlyDeaths) && tips.contains(&TipId::ObjectiveDeaths));
        assert!(tips.iter().filter(|t| t.about_deaths()).count() <= MAX_DEATH_TIPS);
        let early = r.tips.iter().find(|t| t.id == TipId::EarlyDeaths).unwrap();
        assert_eq!(early.times, vec![300_000, 500_000, 700_000]);
        let total: i64 = r.deaths.iter().map(|d| d.loss.total).sum();
        assert_eq!(early.gold, Some(-total as f64));
        assert!(early.chance.unwrap() < 0.0);
    }

    #[test]
    fn kill_value_and_death_timer() {
        assert_eq!(bounty(3, false, false), 300);
        assert_eq!(bounty(9, false, true), 495);
        assert_eq!(bounty(18, true, false), 520);
        assert_eq!(death_timer(1, 60_000), 10.0);
        // Aos 20 min, 10 meios minutos depois dos 15: +4,25%.
        assert!((death_timer(10, 20 * 60_000) - 32.5 * 1.0425).abs() < 1e-9);
        // Com o acréscimo travado em 50%.
        assert_eq!(death_timer(18, 90 * 60_000), 52.5 * 1.5);
    }

    #[test]
    fn missing_farm_costs_gold_and_chance() {
        let g = Game::parse(&details(), Some(&timeline(Vec::new()))).unwrap();
        // 10 CS acima do que se fez em cada minuto: falta ouro e a chance cai.
        let (gold, chance) = farm_cost(&g, 1, |m| {
            Some(g.spot_before(1, (m * 60_000.0) as i64).unwrap().cs as f64 + 10.0)
        });
        assert!((gold + 10.0 * minion_gold(0)).abs() < 1e-9, "{gold}");
        assert!(chance < 0.0);
        // Acima da comparação: o contrário.
        let (gold, chance) = farm_cost(&g, 1, |_| Some(0.0));
        assert!(gold > 0.0 && chance > 0.0);
    }

    #[test]
    fn cost_ranks_tips_and_death_tips_are_capped() {
        let tip = |id, weight, chance: Option<f64>| Tip {
            weight,
            chance,
            ..Tip::of(id)
        };
        let list = vec![
            tip(TipId::Vision, 0.4, None),
            tip(TipId::Deaths, 0.3, Some(-0.2)),
            tip(TipId::Caught, 0.3, Some(-0.01)),
            tip(TipId::EarlyDeaths, 0.7, Some(-0.05)),
            tip(TipId::ObjectiveDeaths, 0.5, Some(-0.08)),
            tip(TipId::CostlyDeath, 0.5, Some(-0.1)),
        ];
        assert_eq!(
            ids(&top(list, 5)),
            [
                TipId::Deaths,
                TipId::CostlyDeath,
                TipId::EarlyDeaths,
                TipId::Vision
            ]
        );
    }

    #[test]
    fn caught_alone_far_from_allies() {
        let far = |t| {
            let mut k = kill(t, 7, 2, &[8]);
            k["position"] = json!({"x": 12000, "y": 12000});
            k
        };
        let r = run(vec![far(1_000_000), far(1_200_000)]);
        assert!(r.deaths.iter().all(|d| d.caught && d.allies == 0));
        assert!(ids(&r.tips).contains(&TipId::Caught));
    }

    #[test]
    fn swings_do_not_overlap() {
        let soul: Vec<_> = (0..4)
            .map(|i| monster(600_000 + i * 1000, 7, "DRAGON"))
            .collect();
        let r = run(soul);
        assert!(!r.swings.is_empty());
        let s = &r.swings[0];
        assert!(s.after < s.before && s.lost.contains(&Objective::Dragon));
        assert!(r.swings.windows(2).all(|w| w[0].to <= w[1].from));
        assert_eq!(r.points.len(), 31);
        assert_eq!(r.points[15].lane_gold, Some(300));
        assert_eq!(r.marks.len(), 4);
    }

    #[test]
    fn thrown_lead_only_in_a_loss() {
        let souls: Vec<_> = (0..4)
            .map(|i| monster(400_000 + i, 2, "DRAGON"))
            .chain([monster(1_200_000, 2, "BARON_NASHOR")])
            .collect();
        assert!(!ids(&run(souls.clone()).tips).contains(&TipId::Thrown));
        let mut lost = details();
        for p in lost["participants"].as_array_mut().unwrap() {
            let blue = p["teamId"] == 100;
            p["stats"]["win"] = json!(!blue);
        }
        let g = Game::parse(&lost, Some(&timeline(souls))).unwrap();
        let r = review(&g, 1, &Line::from_game(&g, 1), None, None);
        assert!(ids(&r.tips).contains(&TipId::Thrown), "{:?}", r.tips);
    }

    #[test]
    fn average_cs_follows_the_lane_curve() {
        use crate::live::{Player as Live, Team};
        let reference = reference();
        // O CS que a comparação ao vivo dá à média no minuto `m` (antes dos 5, a reta desde o zero).
        let live = |position: &str, m: f64| {
            let me = Live {
                alias: "Chogath".into(),
                team: Team::Order,
                position: position.into(),
                items: Vec::new(),
                cs: 0,
                kills: 0,
                deaths: 0,
                assists: 0,
                ward_score: 0.0,
                dead: false,
                spells: Default::default(),
                hidden: false,
                level: 1,
            };
            let at = |m: f64| {
                let v = versus::view(&me, m * 60.0, &reference).unwrap();
                v.lines.iter().find(|l| l.id == "cs").unwrap().reference
            };
            if m < versus::START {
                at(versus::START) * m / versus::START
            } else {
                at(m)
            }
        };
        let positions = ["TOP", "JUNGLE", "MIDDLE", "BOTTOM", "UTILITY"];
        for (lane, position) in positions.into_iter().enumerate() {
            let mut g = Game::parse(&details(), Some(&timeline(Vec::new()))).unwrap();
            g.players[1].lane = Some(lane);
            for f in &mut g.frames {
                f.spots[1].cs = live(position, f.t as f64 / 60_000.0).round() as i64;
            }
            let r = review(
                &g,
                1,
                &Line::from_game(&g, 1),
                Some(reference.clone()),
                None,
            );
            let at = |i: usize| {
                (
                    g.frames[i].spots[1].cs as f64,
                    r.points[i].reference_cs.unwrap(),
                )
            };
            // Quem está na média não fica "atrás" nem "à frente" (a tela pede 8 de CS)...
            for i in 0..r.points.len() {
                let (mine, avg) = at(i);
                assert!(
                    (mine - avg).abs() < 8.0,
                    "{position} aos {i} min: {mine} contra {avg:.1}"
                );
            }
            // ... nem acima ou abaixo em fase nenhuma (rotas até 14, meio até 25, fim; corte de 12%).
            for (a, b) in [(0, 14), (14, 25), (25, 30)] {
                let (mine, avg) = (at(b).0 - at(a).0, at(b).1 - at(a).1);
                assert!(
                    (mine / avg - 1.0).abs() < 0.12,
                    "{position} de {a} a {b}: {mine} contra {avg:.1}"
                );
            }
            // A regra por duração (partidas inteiras) dava de 9 a 11 de CS a mais aos 5 min.
            if matches!(position, "TOP" | "BOTTOM") {
                let whole = reference.averages.expected(Stat::Cs, 5.0).unwrap();
                assert!(
                    whole - at(5).0 >= 8.0,
                    "{position}: {whole:.1} contra {}",
                    at(5).0
                );
            }
        }
        // Sem rota, fica a regra por duração (a de antes).
        let mut g = Game::parse(&details(), Some(&timeline(Vec::new()))).unwrap();
        g.players[1].lane = None;
        let r = review(
            &g,
            1,
            &Line::from_game(&g, 1),
            Some(reference.clone()),
            None,
        );
        assert_eq!(
            r.points[10].reference_cs,
            reference.averages.expected(Stat::Cs, 10.0)
        );
    }

    #[test]
    fn aram_has_no_lanes_nor_win_chance() {
        let mut d = details();
        d["mapId"] = json!(12);
        d["queueId"] = json!(450);
        let g = Game::parse(&d, Some(&timeline(vec![kill(300_000, 7, 2, &[])]))).unwrap();
        let r = review(&g, 1, &Line::from_game(&g, 1), None, None);
        assert!(!r.rift && r.deaths.is_empty() && r.swings.is_empty());
        assert!(r.points.iter().all(|p| p.win.is_none()));
        let with = review(&g, 1, &Line::from_game(&g, 1), Some(reference()), None);
        assert!(with.points.iter().all(|p| p.reference_cs.is_none()));
        assert!(
            r.metrics
                .iter()
                .all(|m| m.id != TipId::Cs && m.id != TipId::Vision)
        );
        assert!(r.tips.is_empty());
    }

    fn habit_line(id: i64, lane: &str, facts: Facts) -> Line {
        Line {
            id,
            created: 1000 - id,
            map: RIFT_MAP,
            lane: lane.into(),
            detail: Some(crate::profile::Detail {
                facts: Some(facts),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    fn early(deaths15: i64) -> Facts {
        Facts {
            deaths15,
            ..Default::default()
        }
    }

    fn habit_ids(h: &[Habit]) -> Vec<(TipId, usize, usize)> {
        h.iter().map(|h| (h.id, h.games, h.total)).collect()
    }

    #[test]
    fn habits_use_the_same_rule_as_the_game() {
        let events = vec![
            kill(300_000, 7, 2, &[8]),
            kill(500_000, 7, 2, &[6, 8]),
            monster(540_000, 7, "DRAGON"),
            kill(700_000, 9, 2, &[]),
        ];
        let g = Game::parse(&details(), Some(&timeline(events))).unwrap();
        let ds = deaths(&g, 1);
        let fired: Vec<TipId> = moments(&g, 1, &ds, &points(&g, 1, None))
            .into_iter()
            .filter(|(worse, _)| *worse)
            .map(|(_, t)| t.id)
            .collect();
        // A mesma partida três vezes (ids diferentes): o que ela tem vira hábito, e só isso.
        let lines: Vec<Line> = (1..=3)
            .map(|id| Line {
                id,
                ..Line::from_game(&g, 1)
            })
            .collect();
        let habits = recurring(&lines);
        assert!(
            habits.iter().any(|h| h.id == TipId::EarlyDeaths),
            "{habits:?}"
        );
        for h in &habits {
            assert!(fired.contains(&h.id), "{} não é ponto na partida", h.id);
            assert_eq!((h.games, h.total), (3, 3));
        }
        for id in [
            TipId::EarlyDeaths,
            TipId::Caught,
            TipId::LaneGold,
            TipId::LaneCs,
        ] {
            if fired.contains(&id) {
                assert!(habits.iter().any(|h| h.id == id), "{id} ficou de fora");
            }
        }
    }

    #[test]
    fn habit_needs_three_games_and_a_third() {
        // Duas em duas: pouco.
        let two: Vec<Line> = (1..=2).map(|i| habit_line(i, "middle", early(4))).collect();
        assert!(recurring(&two).is_empty());
        // 3 de 9: um terço, vale.
        let mut nine: Vec<Line> = (1..=3).map(|i| habit_line(i, "middle", early(5))).collect();
        nine.extend((4..=9).map(|i| habit_line(i, "middle", early(1))));
        assert_eq!(habit_ids(&recurring(&nine)), [(TipId::EarlyDeaths, 3, 9)]);
        // 3 de 10: menos de um terço.
        nine.push(habit_line(10, "middle", early(0)));
        assert!(recurring(&nine).is_empty());
    }

    #[test]
    fn habits_keep_the_role_exceptions() {
        // Três mortes cedo: ponto só para o caçador.
        let jungle: Vec<Line> = (1..=3).map(|i| habit_line(i, "jungle", early(3))).collect();
        assert_eq!(habit_ids(&recurring(&jungle)), [(TipId::EarlyDeaths, 3, 3)]);
        let mid: Vec<Line> = (1..=3).map(|i| habit_line(i, "middle", early(3))).collect();
        assert!(recurring(&mid).is_empty());
        // CS atrás aos 10 não conta para o suporte (nem entra no total); o ouro conta.
        let behind = Facts {
            cs_diff10: Some(-30.0),
            gold_diff15: Some(-1800.0),
            ..Default::default()
        };
        let mut list: Vec<Line> = (1..=3)
            .map(|i| habit_line(i, "support", behind.clone()))
            .collect();
        assert_eq!(habit_ids(&recurring(&list)), [(TipId::LaneGold, 3, 3)]);
        list.extend((4..=6).map(|i| habit_line(i, "bottom", behind.clone())));
        let h = recurring(&list);
        assert!(h.contains(&Habit {
            id: TipId::LaneCs,
            games: 3,
            total: 3
        }));
        assert!(h.contains(&Habit {
            id: TipId::LaneGold,
            games: 6,
            total: 6
        }));
        // Na frente do oponente não é ponto a melhorar.
        let ahead = Facts {
            gold_diff15: Some(2000.0),
            ..Default::default()
        };
        let list: Vec<Line> = (1..=3)
            .map(|i| habit_line(i, "top", ahead.clone()))
            .collect();
        assert!(recurring(&list).is_empty());
    }

    /// Os pontos da fase de rotas de uma partida com você na rota `lane`, `gold` de ouro aos 15 e
    /// `cs` de CS aos 10 contra o oponente (o mesmo do outro time).
    fn lane_points(lane: usize, gold: i64, cs: i64) -> Vec<TipId> {
        let mut g = Game::parse(&details(), Some(&timeline(Vec::new()))).unwrap();
        let foe = g.opponent(1).unwrap();
        g.players[1].lane = Some(lane);
        g.players[foe].lane = Some(lane);
        for f in &mut g.frames {
            f.spots[1].gold = f.spots[foe].gold;
            f.spots[1].cs = f.spots[foe].cs;
        }
        g.frames[15].spots[1].gold += gold;
        g.frames[10].spots[1].cs += cs;
        let ds = deaths(&g, 1);
        moments(&g, 1, &ds, &points(&g, 1, None))
            .into_iter()
            .map(|(_, t)| t.id)
            .filter(|id| matches!(*id, TipId::LaneGold | TipId::LaneCs))
            .collect()
    }

    #[test]
    fn lane_cuts_follow_the_role() {
        // Ouro aos 15: 900 atrás já é ponto para o suporte, não para o atirador.
        assert_eq!(lane_points(4, -900, 0), [TipId::LaneGold]);
        assert!(lane_points(3, -900, 0).is_empty());
        assert_eq!(lane_points(3, -1700, 0), [TipId::LaneGold]);
        // CS aos 10: 20 atrás é ponto no meio, não no topo nem para o caçador (cortes próprios).
        assert_eq!(lane_points(2, 0, -20), [TipId::LaneCs]);
        assert!(lane_points(0, 0, -20).is_empty());
        assert!(lane_points(1, 0, -20).is_empty());
        assert_eq!(lane_points(1, 0, -21), [TipId::LaneCs]);
        // O suporte não tem corte de CS.
        assert!(lane_points(4, 0, -40).is_empty());
        // Mortes cedo e cortes sem rota: os do meio.
        assert!(early_deaths(3, Some(1)) && !early_deaths(3, Some(2)) && !early_deaths(3, None));
        assert_eq!(lane_gold(None), LANE_GOLD[MIDDLE]);
        assert_eq!(lane_cs(None), LANE_CS[MIDDLE]);
    }

    #[test]
    fn habits_only_from_recent_rift_games_with_facts() {
        let mut list: Vec<Line> = (1..=3).map(|i| habit_line(i, "top", early(6))).collect();
        // Refeita, ARAM e partida sem os fatos não contam.
        list[0].remake = true;
        list[1].map = 12;
        list.push(Line {
            id: 50,
            map: RIFT_MAP,
            lane: "top".into(),
            ..Default::default()
        });
        assert!(recurring(&list).is_empty());
        // Só as 20 mais novas: as mortes cedo da 21ª em diante não entram.
        let mut list: Vec<Line> = (1..=20).map(|i| habit_line(i, "top", early(0))).collect();
        list.extend((21..=25).map(|i| habit_line(i, "top", early(6))));
        assert!(recurring(&list).is_empty());
        // Do mais frequente para o menos.
        let both = Facts {
            deaths15: 5,
            caught: 2,
            ..Default::default()
        };
        let mut list: Vec<Line> = (1..=3)
            .map(|i| habit_line(i, "top", both.clone()))
            .collect();
        list.push(habit_line(4, "top", early(5)));
        assert_eq!(
            habit_ids(&recurring(&list)),
            [(TipId::EarlyDeaths, 4, 4), (TipId::Caught, 3, 4)]
        );
    }

    // ----- Causas de cada morte e foco -----

    fn dead(t: i64, x: f64, y: f64, level: i64, killers: &[i64], tags: &[DeathTag]) -> Death {
        Death {
            t,
            zone: zone(x, y, 100),
            x,
            y,
            kind: DeathKind::Solo,
            level,
            killers: killers.to_vec(),
            allies: 0,
            caught: false,
            lost: None,
            loss: Loss::default(),
            chance: -0.01,
            tags: tags.to_vec(),
            gold: None,
        }
    }

    #[test]
    fn behind_is_two_levels_or_an_item_of_gold() {
        let me = Spot {
            level: 6,
            gold: 5000,
            ..Default::default()
        };
        let foe = |level, gold| Spot {
            level,
            gold,
            ..Default::default()
        };
        assert!(behind(&me, &foe(8, 5000)));
        assert!(!behind(&me, &foe(7, 6499)));
        assert!(behind(&me, &foe(6, 6500)));
        assert!(!behind(&me, &foe(4, 3000)));
    }

    #[test]
    fn before_objective_looks_ninety_seconds_ahead() {
        let taken = |t, kind, team| crate::game::Taken {
            t,
            kind,
            team,
            x: 0.0,
            y: 0.0,
        };
        let t = 600_000;
        assert!(before_objective(
            t,
            0.0,
            0.0,
            100,
            &[taken(t + 90_000, Objective::Baron, 200)]
        ));
        assert!(!before_objective(
            t,
            0.0,
            0.0,
            100,
            &[taken(t + 90_001, Objective::Dragon, 200)]
        ));
        // Na briga do objetivo (perto e logo antes) é o `lost`, não esta; longe dele, conta.
        let at = |t, x, y| crate::game::Taken {
            t,
            kind: Objective::Dragon,
            team: 200,
            x,
            y,
        };
        assert!(!before_objective(
            t,
            9800.0,
            4400.0,
            100,
            &[at(t + 10_000, 9866.0, 4414.0)]
        ));
        assert!(before_objective(
            t,
            9800.0,
            4400.0,
            100,
            &[at(t + 30_000, 9866.0, 4414.0)]
        ));
        assert!(before_objective(
            t,
            2000.0,
            12_000.0,
            100,
            &[at(t + 10_000, 9866.0, 4414.0)]
        ));
        // O seu time pegou, era uma torre ou foi antes da morte: não.
        assert!(!before_objective(
            t,
            0.0,
            0.0,
            100,
            &[
                taken(t + 10_000, Objective::Dragon, 100),
                taken(t + 10_000, Objective::Tower, 200),
                taken(t - 1, Objective::Herald, 200),
            ]
        ));
    }

    #[test]
    fn revenge_is_soon_after_respawning_same_place_or_same_foe() {
        // Nível 1 aos 10 min: 10 s morto, renasce aos 610 s.
        let prev = dead(600_000, 5000.0, 5000.0, 1, &[107], &[]);
        let at = |t, x, killers: &[i64]| dead(t, x, 5000.0, 3, killers, &[]);
        assert!(revenge(&prev, &at(669_999, 5000.0, &[103])));
        assert!(!revenge(&prev, &at(670_000, 5000.0, &[103])));
        // Numa luta de time, não.
        let mut fight = at(650_000, 5000.0, &[103]);
        fight.kind = DeathKind::Teamfight;
        assert!(!revenge(&prev, &fight));
        // Longe, mas para o mesmo campeão; longe e outro campeão, não.
        assert!(revenge(&prev, &at(650_000, 12_000.0, &[108, 107])));
        assert!(!revenge(&prev, &at(650_000, 12_000.0, &[108])));
        // A até 3.000 u conta como o mesmo lugar.
        assert!(revenge(&prev, &at(650_000, 8000.0, &[])));
        assert!(!revenge(&prev, &at(650_000, 8001.0, &[])));
    }

    #[test]
    fn first_in_fight_only_in_fights() {
        assert!(first_in_fight(DeathKind::Skirmish, 0));
        assert!(first_in_fight(DeathKind::Teamfight, 0));
        assert!(!first_in_fight(DeathKind::Teamfight, 1));
        assert!(!first_in_fight(DeathKind::Solo, 0));
        assert!(!first_in_fight(DeathKind::Caught, 0));
    }

    #[test]
    fn overextended_is_alone_on_the_enemy_side() {
        // Azul na selva do vermelho e na rota de cima perto da torre inimiga: longe demais.
        assert!(overextended(DeathKind::Solo, 0, 10_000.0, 9000.0, 100));
        assert!(overextended(DeathKind::Caught, 0, 4300.0, 13_900.0, 100));
        // Com um aliado perto, por torre/tropa, ou na própria metade: não.
        assert!(!overextended(DeathKind::Solo, 1, 10_000.0, 9000.0, 100));
        assert!(!overextended(DeathKind::Executed, 0, 10_000.0, 9000.0, 100));
        assert!(!overextended(DeathKind::Solo, 0, 3821.0, 8101.0, 100));
        assert!(!overextended(DeathKind::Solo, 0, 7400.0, 7400.0, 100));
        // O vermelho, espelhado: a selva do azul é o lado inimigo; a dele, não.
        assert!(overextended(DeathKind::Solo, 0, 3821.0, 8101.0, 200));
        assert!(overextended(DeathKind::Solo, 0, 10_500.0, 1000.0, 200));
        assert!(!overextended(DeathKind::Solo, 0, 10_000.0, 9000.0, 200));
    }

    #[test]
    fn greedy_needs_the_gold_in_the_pocket() {
        assert!(!greedy(None));
        assert!(!greedy(Some(1299)));
        assert!(greedy(Some(1300)));
        let mut g = Game::parse(&details(), Some(&timeline(Vec::new()))).unwrap();
        g.frames[5].spots[1].current_gold = Some(1400);
        assert_eq!(pocket(&g, 1, 300_000), Some(1400));
        assert_eq!(pocket(&g, 1, 359_999), Some(1400));
        // O quadro seguinte (sem o dado) já vale.
        assert_eq!(pocket(&g, 1, 360_000), None);
        // Quadro de mais de 60 s antes não vale (o fim da partida, sem quadro depois).
        g.frames.truncate(6);
        assert_eq!(pocket(&g, 1, 360_001), None);
    }

    #[test]
    fn each_death_gets_its_causes() {
        let at = |mut k: serde_json::Value, x: i64, y: i64| {
            k["position"] = json!({"x": x, "y": y});
            k
        };
        let events = vec![
            // Para quem estava 2 níveis acima, com 1.400 no bolso.
            kill(300_000, 7, 2, &[]),
            // De novo no mesmo lugar, logo depois de renascer.
            kill(365_000, 7, 2, &[]),
            // A primeira de uma escaramuça, e o dragão vai 80 s depois (o `lost` só olha 60 s).
            kill(1_000_000, 7, 2, &[]),
            kill(1_005_000, 3, 8, &[]),
            monster(1_080_000, 7, "DRAGON"),
            // Um aliado morreu antes na mesma briga: não é a primeira.
            kill(1_500_000, 8, 3, &[]),
            kill(1_505_000, 8, 2, &[]),
            // Sozinho na selva inimiga.
            at(kill(1_700_000, 9, 2, &[]), 10_000, 9000),
        ];
        let mut g = Game::parse(&details(), Some(&timeline(events))).unwrap();
        g.frames[5].spots[6].level += 2;
        g.frames[5].spots[1].current_gold = Some(1400);
        g.frames[16].spots[1].current_gold = Some(900);
        let ds = deaths(&g, 1);
        let tags: Vec<&[DeathTag]> = ds.iter().map(|d| d.tags.as_slice()).collect();
        use DeathTag::*;
        assert_eq!(
            tags,
            [
                &[Behind, Greedy][..],
                &[Revenge],
                &[BeforeObjective, FirstInFight],
                &[],
                &[Overextended],
            ]
        );
        assert_eq!(ds[2].lost, None);
        let gold: Vec<_> = ds.iter().map(|d| d.gold).collect();
        assert_eq!(gold, [Some(1400), None, Some(900), None, None]);
    }

    fn death_tip(id: TipId, times: &[i64]) -> Tip {
        Tip {
            times: times.to_vec(),
            ..Tip::of(id)
        }
    }

    #[test]
    fn focus_is_the_first_tip_or_the_cause_that_repeats() {
        use DeathTag::*;
        let ds = [
            dead(100_000, 0.0, 0.0, 1, &[], &[Greedy]),
            dead(200_000, 0.0, 0.0, 1, &[], &[Greedy, Revenge]),
            dead(300_000, 0.0, 0.0, 1, &[], &[Revenge]),
            dead(900_000, 0.0, 0.0, 1, &[], &[Revenge]),
        ];
        assert_eq!(focus(&[], &ds), None);
        // Ponto que não é sobre mortes: a regra é a dele.
        let f = focus(
            &[
                death_tip(TipId::Cs, &[]),
                death_tip(TipId::EarlyDeaths, &[]),
            ],
            &ds,
        )
        .unwrap();
        assert_eq!((f.tip, f.rule), (TipId::Cs, TipId::Cs.into()));
        // Mortes cedo (as 3 primeiras): a ganância aparece em 2 delas e empata com a vingança, que
        // vem antes na ordem; a regra é a da causa e os momentos, os do ponto.
        let f = focus(
            &[death_tip(TipId::EarlyDeaths, &[100_000, 200_000, 300_000])],
            &ds,
        )
        .unwrap();
        assert_eq!((f.tip, f.rule), (TipId::EarlyDeaths, Revenge.into()));
        assert_eq!(f.times, [100_000, 200_000, 300_000]);
        let f = focus(&[death_tip(TipId::Caught, &[100_000, 200_000])], &ds).unwrap();
        assert_eq!(f.rule, RuleId::Cause(Greedy));
        // Uma morte só: nenhuma causa se repete.
        let f = focus(&[death_tip(TipId::CostlyDeath, &[300_000])], &ds).unwrap();
        assert_eq!(f.rule, RuleId::Tip(TipId::CostlyDeath));
        // A métrica de mortes olha todas: 3 vinganças.
        let f = focus(&[death_tip(TipId::Deaths, &[])], &ds).unwrap();
        assert_eq!((f.tip, f.rule), (TipId::Deaths, Revenge.into()));
        assert_eq!(f.times, [100_000, 200_000, 300_000, 900_000]);
        // Sem causas nas mortes: a regra do ponto.
        let plain: Vec<Death> = ds
            .iter()
            .map(|d| Death {
                tags: vec![],
                ..d.clone()
            })
            .collect();
        let f = focus(&[death_tip(TipId::Deaths, &[])], &plain).unwrap();
        assert_eq!(f.rule, RuleId::Tip(TipId::Deaths));
    }

    #[test]
    fn causes_and_focus_reach_the_window_with_the_contract_names() {
        let r = run(vec![
            kill(300_000, 7, 2, &[8]),
            kill(500_000, 7, 2, &[6, 8]),
            monster(540_000, 7, "DRAGON"),
            kill(700_000, 9, 2, &[]),
        ]);
        let v = serde_json::to_value(&r).unwrap();
        let focus = &v["focus"];
        assert_eq!(focus["tip"], json!(r.tips[0].id));
        assert!(focus["rule"].is_string() && focus["times"].is_array());
        let d = &v["deaths"][1];
        assert_eq!(d["tags"], json!(["beforeObjective"]));
        assert!(d["gold"].is_null());
        // Os nomes do serde são os mesmos de `DeathTag::id` (os da janela).
        for t in DeathTag::ALL {
            assert_eq!(serde_json::to_value(t).unwrap(), json!(t.id()));
        }
        // Sem pontos a melhorar: `null`.
        let calm = review(
            &Game::parse(&details(), Some(&timeline(Vec::new()))).unwrap(),
            1,
            &Line::default(),
            None,
            None,
        );
        assert!(calm.tips.is_empty(), "{:?}", calm.tips);
        assert!(serde_json::to_value(&calm).unwrap()["focus"].is_null());
    }

    // ----- Fase da derrota, o que aconteceu sem você e o roteiro de revisão -----

    fn pt(minute: f64, team_gold: i64, win: f64) -> Point {
        Point {
            t: (minute * 60_000.0) as i64,
            win: Some(win),
            team_gold,
            lane_gold: None,
            reference_cs: None,
        }
    }

    fn phase(points: &[Point]) -> Option<(GamePhase, i64)> {
        lost_phase(points, false).map(|l| (l.phase, l.gold))
    }

    #[test]
    fn lost_phase_is_where_the_team_gold_fell_most() {
        use GamePhase::*;
        // Rotas +500, meio −2.000, fim +500: o meio.
        let game = [
            pt(0.0, 0, 0.5),
            pt(7.0, 300, 0.5),
            pt(14.0, 500, 0.55),
            pt(25.0, -1500, 0.3),
            pt(30.5, -1000, 0.2),
        ];
        assert_eq!(phase(&game), Some((Mid, -2000)));
        // Só em derrota.
        assert_eq!(lost_phase(&game, true), None);
        // Empate: a mais cedo.
        let tie = [pt(0.0, 0, 0.5), pt(14.0, -1000, 0.4), pt(25.0, -2000, 0.3)];
        assert_eq!(phase(&tie), Some((Early, -1000)));
        // Partida de 20 min: não há fim de jogo; o meio vai até o último ponto.
        let short = [pt(0.0, 0, 0.5), pt(14.0, 200, 0.5), pt(20.0, -800, 0.3)];
        assert_eq!(phase(&short), Some((Mid, -1000)));
        // Sem queda de ouro em nenhuma (perdeu à frente): a fase em que a chance mais caiu, com a
        // variação de ouro dela (que não é queda).
        let ahead = [
            pt(0.0, 0, 0.5),
            pt(14.0, 1000, 0.6),
            pt(25.0, 1500, 0.45),
            pt(32.0, 3000, 0.35),
        ];
        assert_eq!(phase(&ahead), Some((Mid, 500)));
        // Nem ouro nem chance caíram: nada.
        let up = [pt(0.0, 0, 0.5), pt(14.0, 100, 0.6), pt(25.0, 200, 0.7)];
        assert_eq!(phase(&up), None);
        assert_eq!(phase(&[]), None);
    }

    #[test]
    fn close_game_stays_near_even() {
        let at = |wins: &[f64]| -> Vec<Point> {
            wins.iter()
                .enumerate()
                .map(|(i, w)| pt(i as f64, 0, *w))
                .collect()
        };
        // 3 de 5 entre 35% e 65% (os limites contam): 60%, vale.
        assert!(close(&at(&[0.35, 0.5, 0.65, 0.8, 0.9])));
        assert!(!close(&at(&[0.34, 0.5, 0.65, 0.8, 0.9])));
        // Sem a chance (fora do Rift), nunca.
        let aram: Vec<Point> = at(&[0.5; 5])
            .into_iter()
            .map(|p| Point { win: None, ..p })
            .collect();
        assert!(!close(&aram) && !close(&[]));
    }

    /// Um abate em (`x`, `y`).
    fn kill_at(
        t: i64,
        killer: i64,
        victim: i64,
        assists: &[i64],
        x: i64,
        y: i64,
    ) -> serde_json::Value {
        let mut k = kill(t, killer, victim, assists);
        k["position"] = json!({"x": x, "y": y});
        k
    }

    fn monster_at(t: i64, killer: i64, kind: &str, x: i64, y: i64) -> serde_json::Value {
        let mut m = monster(t, killer, kind);
        m["position"] = json!({"x": x, "y": y});
        m
    }

    #[test]
    fn fights_chain_deaths_close_in_time_and_place() {
        let g = Game::parse(
            &details(),
            Some(&timeline(vec![
                // Uma luta: cada morte a até 15 s e 3.000 u da anterior (a última a 20 s da primeira).
                kill_at(600_000, 8, 3, &[], 10_000, 10_000),
                kill_at(610_000, 3, 8, &[], 11_000, 10_000),
                kill_at(620_000, 9, 4, &[], 12_500, 10_000),
                // Duas mortes só: não é luta.
                kill_at(900_000, 8, 3, &[], 5000, 5000),
                kill_at(905_000, 3, 8, &[], 5000, 5000),
                // Longe da luta de antes no mapa: outra.
                kill_at(1_200_000, 8, 3, &[], 2000, 2000),
                kill_at(1_201_000, 8, 4, &[], 2000, 2000),
                kill_at(1_202_000, 3, 9, &[], 2000, 2000),
                kill_at(1_203_000, 9, 5, &[], 12_000, 12_000),
            ])),
        )
        .unwrap();
        assert_eq!(fights(&g), [vec![0, 1, 2], vec![5, 6, 7]]);
    }

    #[test]
    fn objectives_the_enemy_took_without_you() {
        let g = Game::parse(
            &details(),
            Some(&timeline(vec![
                // Você morre aos 10:00 (nível 6: 16 s); o dragão vai aos 10:05, com você morto.
                kill(600_000, 7, 2, &[]),
                monster_at(605_000, 7, "DRAGON", 9866, 4414),
                // Vivo, em (2.000, 7.000): o dragão longe (8.280 u) conta; o barão a 4.592 u, não.
                monster_at(1_300_000, 7, "DRAGON", 9866, 4414),
                monster_at(1_500_000, 7, "BARON_NASHOR", 5007, 10_471),
                // Do seu time, ou sem posição com você vivo: não.
                monster_at(1_600_000, 3, "DRAGON", 9866, 4414),
                monster(1_700_000, 8, "RIFTHERALD"),
                // Um ninho de larvas (uma morte por larva, longe de você) conta uma vez só.
                monster_at(1_800_000, 7, "HORDE", 12_000, 12_000),
                monster_at(1_810_000, 7, "HORDE", 12_000, 12_000),
                monster_at(1_820_000, 7, "HORDE", 12_000, 12_000),
            ])),
        )
        .unwrap();
        let m = missed_in(&g, 1, &fights(&g));
        let got: Vec<_> = m.iter().map(|x| (x.t, x.objective, x.dead)).collect();
        assert_eq!(
            got,
            [
                (605_000, Some(Objective::Dragon), true),
                (1_300_000, Some(Objective::Dragon), false),
                (1_800_000, Some(Objective::Grubs), false),
            ]
        );
        assert_eq!(m[0].distance, 0);
        assert_eq!(m[1].distance, 8280);
        assert!(m.iter().all(|x| x.kind == MissedKind::Objective));
        // Renascido (16 s depois), já não está morto.
        assert!(dead_at(&g, 1, 615_999) && !dead_at(&g, 1, 616_000));
    }

    #[test]
    fn fights_of_your_team_without_you() {
        let fight = |t: i64, x: i64, y: i64, assist: &[i64]| {
            vec![
                kill_at(t, 8, 3, &[], x, y),
                kill_at(t + 3000, 3, 8, assist, x, y),
                kill_at(t + 6000, 9, 4, &[], x, y),
            ]
        };
        let mut events = Vec::new();
        // Longe de você (em 2.000, 7.000): sem você.
        events.extend(fight(1_200_000, 10_000, 10_000, &[]));
        // Você ajudou num abate: estava nela.
        events.extend(fight(1_500_000, 10_000, 10_000, &[2]));
        // A 2.059 u de você: perto, não conta.
        events.extend(fight(1_700_000, 3800, 8000, &[]));
        // Você morto na primeira morte dela: não conta como "sem você".
        events.push(kill(1_799_000, 7, 2, &[]));
        events.extend(fight(1_800_000, 10_000, 10_000, &[]));
        let g = Game::parse(&details(), Some(&timeline(events))).unwrap();
        let m = missed_in(&g, 1, &fights(&g));
        assert_eq!(m.len(), 1, "{m:?}");
        assert_eq!(
            (m[0].t, m[0].kind, m[0].objective, m[0].dead, m[0].distance),
            (1_200_000, MissedKind::Fight, None, false, 8544)
        );
    }

    #[test]
    fn replay_moments_do_not_repeat() {
        use MomentKind::*;
        let list = moments_to_watch(&[
            (Some(600_000), FirstDeath),
            (Some(620_000), FirstObjectiveLost),
            (Some(400_000), CostliestFight),
        ]);
        // O objetivo a 20 s da primeira morte é o mesmo momento: fica a morte. Em ordem de tempo.
        let got: Vec<_> = list.iter().map(|m| (m.t, m.kind)).collect();
        assert_eq!(got, [(400_000, CostliestFight), (600_000, FirstDeath)]);
        assert!(moments_to_watch(&[(None, FirstDeath)]).is_empty());
        // Numa partida: a primeira morte, o primeiro objetivo do inimigo e a luta que tirou chance
        // (três aliados mortos e o dragão do inimigo logo depois).
        let mut events = vec![
            kill(300_000, 7, 2, &[]),
            monster(800_000, 8, "RIFTHERALD"),
            kill_at(1_200_000, 8, 3, &[], 10_000, 10_000),
            kill_at(1_203_000, 8, 4, &[], 10_000, 10_000),
            kill_at(1_206_000, 9, 5, &[], 10_000, 10_000),
            monster_at(1_212_000, 7, "DRAGON", 9866, 4414),
        ];
        let g = Game::parse(&details(), Some(&timeline(events.clone()))).unwrap();
        let got: Vec<_> = replay(&g, 1).iter().map(|m| (m.t, m.kind)).collect();
        assert_eq!(
            got,
            [
                (300_000, FirstDeath),
                (800_000, FirstObjectiveLost),
                (1_200_000, CostliestFight),
            ]
        );
        // Uma luta em que o seu time ganhou não é "a que mais custou".
        events.truncate(2);
        events.extend([
            kill_at(1_200_000, 3, 8, &[], 10_000, 10_000),
            kill_at(1_203_000, 3, 9, &[], 10_000, 10_000),
            kill_at(1_206_000, 4, 10, &[], 10_000, 10_000),
            monster_at(1_212_000, 3, "DRAGON", 9866, 4414),
        ]);
        let g = Game::parse(&details(), Some(&timeline(events))).unwrap();
        assert!(replay(&g, 1).iter().all(|m| m.kind != CostliestFight));
    }

    #[test]
    fn ids_keep_the_names_the_window_and_the_saved_games_use() {
        // Os nomes de antes dos enums (`&str`), um por variante: o JSON e o `Facts::focus` guardado
        // não mudam.
        let tips = [
            (TipId::Cs, "cs"),
            (TipId::Gold, "gold"),
            (TipId::Damage, "damage"),
            (TipId::Deaths, "deaths"),
            (TipId::Takedowns, "takedowns"),
            (TipId::Kp, "kp"),
            (TipId::DamageShare, "damageShare"),
            (TipId::Vision, "vision"),
            (TipId::Objectives, "objectives"),
            (TipId::Turrets, "turrets"),
            (TipId::EarlyDeaths, "earlyDeaths"),
            (TipId::ObjectiveDeaths, "objectiveDeaths"),
            (TipId::Caught, "caught"),
            (TipId::CostlyDeath, "costlyDeath"),
            (TipId::Thrown, "thrown"),
            (TipId::FarmDrop, "farmDrop"),
            (TipId::ControlWards, "controlWards"),
            (TipId::LaneGold, "laneGold"),
            (TipId::LaneCs, "laneCs"),
        ];
        assert_eq!(tips.map(|(t, _)| t), TipId::ALL);
        let causes = [
            (DeathTag::Behind, "behind"),
            (DeathTag::BeforeObjective, "beforeObjective"),
            (DeathTag::Revenge, "revenge"),
            (DeathTag::FirstInFight, "firstInFight"),
            (DeathTag::Overextended, "overextended"),
            (DeathTag::Greedy, "greedy"),
        ];
        assert_eq!(causes.map(|(c, _)| c), DeathTag::ALL);
        for (t, name) in tips {
            assert_eq!(serde_json::to_value(t).unwrap(), json!(name));
            assert_eq!(serde_json::from_value::<TipId>(json!(name)).unwrap(), t);
            assert_eq!(t.to_string(), name);
        }
        let rules = tips
            .map(|(t, name)| (RuleId::Tip(t), name))
            .into_iter()
            .chain(causes.map(|(c, name)| (RuleId::Cause(c), name)));
        for (r, name) in rules {
            assert_eq!(serde_json::to_value(r).unwrap(), json!(name));
            assert_eq!(serde_json::from_value::<RuleId>(json!(name)).unwrap(), r);
            assert_eq!(RuleId::parse(name), Some(r));
            assert_eq!(r.to_string(), name);
        }
        // Texto que o app não conhece (de uma versão mais nova): nada, sem erro.
        assert_eq!(RuleId::parse("nada"), None);
        assert_eq!(RuleId::parse(""), None);
        // As regras que a janela conhece (`review.rule.<id>`): as 20 de antes dos enums. As
        // métricas que nunca viram ponto não viram regra.
        let names: Vec<String> = RuleId::all().iter().map(|r| r.to_string()).collect();
        assert_eq!(
            names,
            [
                "cs",
                "damage",
                "deaths",
                "kp",
                "vision",
                "earlyDeaths",
                "objectiveDeaths",
                "caught",
                "costlyDeath",
                "thrown",
                "farmDrop",
                "controlWards",
                "laneGold",
                "laneCs",
                "behind",
                "beforeObjective",
                "revenge",
                "firstInFight",
                "overextended",
                "greedy",
            ]
        );
    }

    #[test]
    fn phase_three_reaches_the_window_with_the_contract_names() {
        let mut lost = details();
        for p in lost["participants"].as_array_mut().unwrap() {
            let blue = p["teamId"] == 100;
            p["stats"]["win"] = json!(!blue);
        }
        let events = vec![
            kill(600_000, 7, 2, &[]),
            monster_at(605_000, 7, "DRAGON", 9866, 4414),
        ];
        let mut g = Game::parse(&lost, Some(&timeline(events))).unwrap();
        // O azul ganha 300 de ouro por minuto e o vermelho 400: 500 a menos por minuto no time.
        for f in &mut g.frames {
            for s in &mut f.spots[..5] {
                s.gold = 500 + f.t / 60_000 * 300;
            }
        }
        let mut r = review(&g, 1, &Line::from_game(&g, 1), None, None);
        r.rule = Some(crate::history::RuleCheck {
            rule: RuleId::Cause(DeathTag::Greedy),
            kept: true,
            games: 3,
            kept_games: 2,
        });
        let v = serde_json::to_value(&r).unwrap();
        // 14 min × 500: a fase de rotas é a que mais perdeu ouro.
        assert_eq!(v["lostPhase"], json!({"phase": "early", "gold": -7000}));
        assert_eq!(
            v["missed"][0],
            json!({"t": 605_000, "kind": "objective", "objective": "dragon", "dead": true, "distance": 0})
        );
        assert_eq!(v["replay"][0], json!({"t": 600_000, "kind": "firstDeath"}));
        assert!(v["close"].is_boolean());
        assert_eq!(
            v["rule"],
            json!({"rule": "greedy", "kept": true, "games": 3, "keptGames": 2})
        );
        for (p, name) in GamePhase::ALL.into_iter().zip(["early", "mid", "late"]) {
            assert_eq!(serde_json::to_value(p).unwrap(), json!(name));
        }
        assert_eq!(
            serde_json::to_value(MomentKind::FirstObjectiveLost).unwrap(),
            json!("firstObjectiveLost")
        );
        assert_eq!(
            serde_json::to_value(MomentKind::CostliestFight).unwrap(),
            json!("costliestFight")
        );
        // Vitória: sem a fase; fora do Rift, nada disso.
        let won = Game::parse(&details(), Some(&timeline(vec![]))).unwrap();
        assert!(
            review(&won, 1, &Line::default(), None, None)
                .lost_phase
                .is_none()
        );
        let mut d = details();
        d["mapId"] = json!(12);
        let aram = Game::parse(&d, Some(&timeline(vec![kill(300_000, 7, 2, &[])]))).unwrap();
        let r = review(&aram, 1, &Line::default(), None, None);
        assert!(r.missed.is_empty() && r.replay.is_empty() && !r.close && r.lost_phase.is_none());
    }
}
