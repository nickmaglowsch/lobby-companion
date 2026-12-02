//! Análise de uma partida terminada: os seus números contra o campeão no próximo elo (lolalytics),
//! contra o oponente de rota e contra as suas próprias médias; a chance de vitória ao longo da
//! partida, as viradas, as suas mortes e o que dava para ter feito melhor.
//!
//! Só estatística (nada de LLM): cada ponto vem de uma regra com corte fixo, abaixo. Nada de nota,
//! ranking ou MMR próprios (proibido pela Riot), e os outros jogadores são só o campeão.
//!
//! Ficaram de fora, de propósito, sinais que não anteciparam resultado pior na calibração do
//! lol-review (2.918 decisões): ouro parado na mochila e vida baixa, por exemplo.

use crate::game::{Game, Objective, Player, RIFT_MAP, Spot, Zone, lane_name, zone};
use crate::lola::averages::{Reference, Stat};
use crate::profile::{Line, LpChange, Usual};
use crate::winprob;
use serde::Serialize;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Good,
    Even,
    Bad,
}

/// Um número seu e com o que se compara (o que não existe vem `None`).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Metric {
    pub id: &'static str,
    pub mine: f64,
    /// Campeão na lane no próximo elo.
    pub reference: Option<f64>,
    pub opponent: Option<f64>,
    /// Suas partidas recentes.
    pub usual: Option<f64>,
    pub lower_better: bool,
    /// Contra a referência; sem ela, contra a sua média; sem as duas, contra o oponente.
    pub verdict: Option<Verdict>,
}

/// Um ponto a melhorar (ou um destaque). O texto é da janela (`review.tip.<id>`), com estes números.
#[derive(Debug, Clone, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Tip {
    pub id: &'static str,
    pub value: f64,
    /// Com o que se compara.
    pub target: f64,
    /// "reference", "usual" ou "opponent" ("" = o ponto não é uma comparação).
    pub against: &'static str,
    /// Momentos da partida (ms).
    pub times: Vec<i64>,
    #[serde(skip)]
    weight: f64,
}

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
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Mark {
    pub t: i64,
    pub kind: Objective,
    pub ally: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Death {
    pub t: i64,
    pub zone: Zone,
    /// Campeões que participaram (quem matou primeiro); vazio = torre, tropa ou monstro.
    pub killers: Vec<i64>,
    /// Aliados por perto (estimado pelas posições de cada minuto).
    pub allies: usize,
    /// Dois ou mais inimigos e nenhum aliado por perto.
    pub caught: bool,
    /// Monstro épico que o inimigo pegou logo depois.
    pub lost: Option<Objective>,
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
    /// Você morreu nela.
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
}

/// O que cada métrica pesa na hora de escolher o que mostrar.
fn weight(id: &str) -> f64 {
    match id {
        "deaths" => 1.2,
        "cs" => 1.1,
        "damage" => 0.9,
        "kp" | "vision" => 0.8,
        _ => 0.6,
    }
}

fn verdict(mine: f64, other: f64, lower_better: bool) -> Verdict {
    if other <= 0.0 {
        return Verdict::Even;
    }
    let gain = (mine / other - 1.0) * if lower_better { -1.0 } else { 1.0 };
    if gain >= MARGIN {
        Verdict::Good
    } else if gain <= -MARGIN {
        Verdict::Bad
    } else {
        Verdict::Even
    }
}

impl Metric {
    fn new(id: &'static str, mine: f64) -> Self {
        Self {
            id,
            mine,
            reference: None,
            opponent: None,
            usual: None,
            lower_better: id == "deaths",
            verdict: None,
        }
    }

    /// Com o que o veredito compara: a referência, a sua média ou o oponente, nesta ordem.
    fn base(&self) -> Option<(f64, &'static str)> {
        self.reference
            .map(|x| (x, "reference"))
            .or(self.usual.map(|x| (x, "usual")))
            .or(self.opponent.map(|x| (x, "opponent")))
    }

    fn judge(mut self) -> Self {
        // Uma morte a mais ou a menos não diz nada: a diferença precisa passar de uma.
        self.verdict = self.base().map(|(other, _)| {
            if self.id == "deaths" && (self.mine - other).abs() < 1.5 {
                Verdict::Even
            } else {
                verdict(self.mine, other, self.lower_better)
            }
        });
        self
    }

    fn tip(&self) -> Option<Tip> {
        let (target, against) = self.base()?;
        let off = if target > 0.0 {
            (self.mine / target - 1.0).abs()
        } else {
            0.0
        };
        Some(Tip {
            id: self.id,
            value: self.mine,
            target,
            against,
            times: Vec::new(),
            weight: off.min(1.0) * weight(self.id),
        })
    }
}

/// Quem é do mesmo time que `me`.
fn ally(g: &Game, me: usize, i: usize) -> bool {
    g.players[i].team == g.players[me].team
}

/// Soma do time do jogador (no mínimo 1, para dividir).
fn team_total(g: &Game, of: &Player, f: fn(&Player) -> i64) -> f64 {
    g.players
        .iter()
        .filter(|x| x.team == of.team)
        .map(f)
        .sum::<i64>()
        .max(1) as f64
}

/// Participação nos abates do time, 0–1.
fn kill_share(g: &Game, x: &Player) -> f64 {
    (x.kills + x.assists) as f64 / team_total(g, x, |y| y.kills)
}

fn metrics(
    g: &Game,
    me: usize,
    reference: Option<&Reference>,
    usual: Option<&Usual>,
) -> Vec<Metric> {
    let minutes = g.minutes();
    let p = &g.players[me];
    let foe = g.opponent(me).map(|i| &g.players[i]);
    let kp = |x: &Player| kill_share(g, x);
    let share = |x: &Player| x.damage as f64 / team_total(g, x, |y| y.damage);
    // Total esperado numa partida desta duração.
    let expected = |s: Stat| reference.and_then(|r| r.averages.expected(s, minutes));
    let mine = |s: Stat| usual.map(|u| u.expected(s));
    let rate = |x: Option<f64>| x.map(|x| x / minutes);
    let support = p.lane == Some(4);
    let mut out = Vec::new();
    let mut add = |id, value: &dyn Fn(&Player) -> f64, reference: Option<f64>, usual| {
        out.push(
            Metric {
                reference,
                usual,
                opponent: foe.map(value),
                ..Metric::new(id, value(p))
            }
            .judge(),
        );
    };
    // CS não é função do suporte; no ARAM as tropas são de todos.
    if !support && g.map == RIFT_MAP {
        add(
            "cs",
            &|x| x.cs as f64 / minutes,
            rate(expected(Stat::Cs)),
            rate(mine(Stat::Cs)),
        );
    }
    add(
        "gold",
        &|x| x.gold as f64 / minutes,
        rate(expected(Stat::Gold)),
        rate(mine(Stat::Gold)),
    );
    add(
        "damage",
        &|x| x.damage as f64 / minutes,
        rate(expected(Stat::Damage)),
        rate(mine(Stat::Damage)),
    );
    add(
        "deaths",
        &|x| x.deaths as f64,
        expected(Stat::Deaths),
        mine(Stat::Deaths),
    );
    add(
        "takedowns",
        &|x| (x.kills + x.assists) as f64,
        expected(Stat::Takedowns),
        mine(Stat::Takedowns),
    );
    add("kp", &kp, None, usual.and_then(|u| u.kp));
    add(
        "damageShare",
        &share,
        None,
        usual.and_then(|u| u.damage_share),
    );
    if g.map == RIFT_MAP {
        add(
            "vision",
            &|x| x.vision as f64 / minutes,
            None,
            rate(mine(Stat::Vision)),
        );
        add("objectives", &|x| x.objective_damage as f64, None, None);
        add("turrets", &|x| x.turret_damage as f64, None, None);
    }
    out
}

pub(crate) fn deaths(g: &Game, me: usize) -> Vec<Death> {
    let team = g.players[me].team;
    g.kills
        .iter()
        .filter(|k| k.victim == me)
        .map(|k| {
            let involved: Vec<usize> = k
                .killer
                .into_iter()
                .chain(k.assists.iter().copied())
                .filter(|i| !ally(g, me, *i))
                .collect();
            let allies = (0..g.players.len())
                .filter(|i| *i != me && ally(g, me, *i))
                .filter(|i| {
                    g.position(*i, k.t)
                        .is_some_and(|(x, y)| (x - k.x).hypot(y - k.y) <= NEAR)
                })
                .count();
            Death {
                t: k.t,
                zone: zone(k.x, k.y, team),
                caught: involved.len() >= 2 && allies == 0,
                killers: involved.iter().map(|i| g.players[*i].champion).collect(),
                allies,
                lost: g
                    .objectives
                    .iter()
                    .find(|o| {
                        o.kind.epic() && o.team != team && (0..=AFTER_DEATH).contains(&(o.t - k.t))
                    })
                    .map(|o| o.kind),
            }
        })
        .collect()
}

/// As maiores variações da chance de vitória, sem sobreposição, em ordem de tempo.
fn swings(g: &Game, me: usize) -> Vec<Swing> {
    const STEP: i64 = 10_000;
    let team = g.players[me].team;
    let end = g.frames.last().map_or(0, |f| f.t);
    let chance: Vec<f64> = (0..=end / STEP)
        .map(|i| winprob::at(g, team, i * STEP))
        .collect();
    let width = (SWING / STEP) as usize;
    let mut windows: Vec<(usize, f64)> = (0..chance.len().saturating_sub(width))
        .map(|i| (i, chance[i + width] - chance[i]))
        .filter(|(_, d)| d.abs() >= MIN_SWING)
        .collect();
    windows.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()).then(a.0.cmp(&b.0)));
    let mut picked: Vec<usize> = Vec::new();
    for (i, _) in windows {
        if picked.len() < 4 && picked.iter().all(|p| p.abs_diff(i) >= width) {
            picked.push(i);
        }
    }
    picked.sort_unstable();
    picked
        .into_iter()
        .map(|i| {
            let (from, to) = (i as i64 * STEP, (i + width) as i64 * STEP);
            let inside = |t: i64| (from..=to).contains(&t);
            let fell = |mine: bool| {
                g.kills
                    .iter()
                    .filter(|k| inside(k.t) && ally(g, me, k.victim) == mine)
                    .count()
            };
            let got = |mine: bool| {
                g.objectives
                    .iter()
                    .filter(|o| inside(o.t) && (o.team == team) == mine)
                    .map(|o| o.kind)
                    .collect::<Vec<_>>()
            };
            Swing {
                from,
                to,
                before: chance[i],
                after: chance[i + width],
                kills: fell(false),
                deaths: fell(true),
                died: g.kills.iter().any(|k| inside(k.t) && k.victim == me),
                taken: got(true),
                lost: got(false),
            }
        })
        .collect()
}

/// Pontos que vêm da linha do tempo, com a direção (verdadeiro = a melhorar).
fn moments(g: &Game, me: usize, deaths: &[Death], points: &[Point]) -> Vec<(bool, Tip)> {
    let mut out = Vec::new();
    let mut bad = |id, value: f64, target: f64, times: Vec<i64>, weight: f64| {
        out.push((
            true,
            Tip {
                id,
                value,
                target,
                times,
                weight,
                ..Default::default()
            },
        ));
    };
    let times = |f: &dyn Fn(&Death) -> bool| -> Vec<i64> {
        deaths.iter().filter(|d| f(d)).map(|d| d.t).collect()
    };
    // Cortes no quarto de cima de 1.440 jogadores em 144 ranqueadas (2026-12-01).
    let lane = g.players[me].lane;
    let early = times(&|d| d.t < 900_000);
    if early.len() >= if lane == Some(1) { 3 } else { 4 } {
        bad("earlyDeaths", early.len() as f64, 0.0, early, 0.7);
    }
    let lost = times(&|d| d.lost.is_some());
    if !lost.is_empty() {
        let n = lost.len() as f64;
        bad("objectiveDeaths", n, 0.0, lost, 0.3 + 0.2 * n);
    }
    let caught = times(&|d| d.caught);
    if caught.len() >= 2 {
        bad(
            "caught",
            caught.len() as f64,
            deaths.len() as f64,
            caught.clone(),
            0.2 + 0.15 * caught.len() as f64,
        );
    }
    // Vantagem jogada fora.
    let best = points
        .iter()
        .filter_map(|p| Some((p.t, p.win?)))
        .max_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((t, win)) = best.filter(|b| b.1 >= 0.75)
        && !g.players[me].win
    {
        bad("thrown", win, 0.0, vec![t], 0.5);
    }
    // Farm que cai depois da fase de rotas (só quem vive de tropas).
    if matches!(lane, Some(0 | 2 | 3))
        && let (Some(a), Some(b)) = (g.frame_at(15), g.frames.last())
        && b.t >= 24 * 60_000
    {
        let before = a.spots[me].cs as f64 / 15.0;
        let after = (b.spots[me].cs - a.spots[me].cs) as f64 / ((b.t - a.t) as f64 / 60_000.0);
        if before >= 5.0 && after < before * 0.7 {
            bad("farmDrop", after, before, Vec::new(), 0.45);
        }
    }
    if g.map == RIFT_MAP && lane != Some(4) && g.minutes() >= 20.0 {
        let mine = g.players[me].control_wards;
        let foe = g.opponent(me).map_or(0, |i| g.players[i].control_wards);
        if mine == 0 && foe >= 1 {
            bad("controlWards", 0.0, foe as f64, Vec::new(), 0.25);
        }
    }
    // Fase de rotas contra o oponente direto.
    if let Some(foe) = g.opponent(me) {
        let diff = |minute, f: fn(&crate::game::Spot) -> i64| {
            let s = &g.frame_at(minute)?.spots;
            Some(f(&s[me]) - f(&s[foe]))
        };
        let mut lane_tip = |id, d: Option<i64>, cut: i64| {
            if let Some(d) = d.filter(|d| d.abs() >= cut) {
                let tip = Tip {
                    id,
                    value: d as f64,
                    weight: 0.35 + 0.15 * (d.abs() as f64 / cut as f64).min(3.0),
                    ..Default::default()
                };
                out.push((d < 0, tip));
            }
        };
        lane_tip("laneGold", diff(15, |s| s.gold), 1400);
        if lane != Some(4) {
            lane_tip("laneCs", diff(10, |s| s.cs), 20);
        }
    }
    out
}

/// Os mais pesados primeiro, até `max`.
fn top(mut list: Vec<Tip>, max: usize) -> Vec<Tip> {
    list.sort_by(|a, b| b.weight.total_cmp(&a.weight));
    list.truncate(max);
    list
}

fn points(g: &Game, me: usize) -> Vec<Point> {
    let team = g.players[me].team;
    let side = if team == 100 { 1 } else { -1 };
    let foe = g.opponent(me);
    g.frames
        .iter()
        .map(|f| Point {
            t: f.t,
            win: (g.map == RIFT_MAP).then(|| winprob::at(g, team, f.t)),
            team_gold: f
                .spots
                .iter()
                .zip(&g.players)
                .map(|(s, p)| s.gold * if p.team == 100 { side } else { -side })
                .sum(),
            lane_gold: foe.map(|i| f.spots[me].gold - f.spots[i].gold),
        })
        .collect()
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
    let points = points(g, me);
    let deaths = if rift { deaths(g, me) } else { Vec::new() };
    let (mut tips, mut highlights) = (Vec::new(), Vec::new());
    for m in &metrics {
        // Ouro repete CS e abates; dano a objetivos e torres depende demais do campeão.
        if matches!(
            m.id,
            "gold" | "takedowns" | "objectives" | "turrets" | "damageShare"
        ) {
            continue;
        }
        match (m.verdict, m.tip()) {
            (Some(Verdict::Bad), Some(t)) => tips.push(t),
            (Some(Verdict::Good), Some(t)) => highlights.push(t),
            _ => {}
        }
    }
    if rift {
        for (worse, tip) in moments(g, me, &deaths, &points) {
            if worse { &mut tips } else { &mut highlights }.push(tip);
        }
    }
    let series = |i: usize, f: fn(&Spot) -> i64| g.frames.iter().map(|x| f(&x.spots[i])).collect();
    let rows = g
        .players
        .iter()
        .enumerate()
        .map(|(i, x)| Row {
            champion: x.champion,
            lane: lane_name(x.lane),
            ally: x.team == p.team,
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
            kp: kill_share(g, x),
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
                gold: series(i, |s| s.gold),
                cs: series(i, |s| s.cs),
                level: series(i, |s| s.level),
            },
        })
        .collect();
    Review {
        id: g.id,
        queue: g.queue,
        rift,
        created: g.created,
        duration: g.duration,
        patch: g.patch.clone(),
        win: p.win,
        champion: p.champion,
        lane: lane_name(p.lane),
        opponent: g.opponent(me).map_or(0, |i| g.players[i].champion),
        lp: line.lp.clone(),
        usual_games: usual.map_or(0, |u| u.games),
        swings: if rift { swings(g, me) } else { Vec::new() },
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
        tips: top(tips, MAX_TIPS),
        highlights: top(highlights, MAX_HIGHLIGHTS),
        mine: side(g, p.team),
        theirs: side(g, 300 - p.team),
        reference,
        metrics,
        points,
        deaths,
        rows,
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

    fn metric<'a>(r: &'a Review, id: &str) -> &'a Metric {
        r.metrics.iter().find(|m| m.id == id).unwrap()
    }

    fn ids(list: &[Tip]) -> Vec<&str> {
        list.iter().map(|t| t.id).collect()
    }

    #[test]
    fn compares_with_the_reference() {
        let r = run(Vec::new());
        // 180 de CS em 30 min = 6/min contra 8/min; 18 mil de dano contra 12 mil.
        let cs = metric(&r, "cs");
        assert_eq!((cs.mine, cs.reference), (6.0, Some(8.0)));
        assert_eq!(cs.verdict, Some(Verdict::Bad));
        assert_eq!(metric(&r, "damage").verdict, Some(Verdict::Good));
        assert_eq!(metric(&r, "gold").verdict, Some(Verdict::Even));
        // 3 mortes contra 5: passa de uma e meia.
        let deaths = metric(&r, "deaths");
        assert_eq!(
            (deaths.verdict, deaths.lower_better),
            (Some(Verdict::Good), true)
        );
        assert_eq!(metric(&r, "kp").opponent, Some(0.5));
        assert_eq!(ids(&r.tips), ["cs"]);
        assert!(ids(&r.highlights).contains(&"damage"));
        assert_eq!(r.tips[0].against, "reference");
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
            ..Metric::new("deaths", 4.0)
        };
        assert_eq!(m.clone().judge().verdict, Some(Verdict::Even));
        let m = Metric { mine: 5.0, ..m };
        assert_eq!(m.judge().verdict, Some(Verdict::Bad));
        assert_eq!(Metric::new("kp", 0.5).judge().verdict, None);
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
        // O aliado 3 fica em (3000, 7000), a menos de 2500: não foi pego sozinho.
        assert!(r.deaths[0].allies >= 1 && !r.deaths[0].caught);
        assert_eq!(r.deaths[1].lost, Some(Objective::Dragon));
        assert_eq!(r.deaths[2].lost, None);
        let tips = ids(&r.tips);
        assert!(tips.contains(&"earlyDeaths") && tips.contains(&"objectiveDeaths"));
        assert!(!tips.contains(&"caught"));
        let early = r.tips.iter().find(|t| t.id == "earlyDeaths").unwrap();
        assert_eq!(early.times, vec![300_000, 500_000, 700_000]);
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
        assert!(ids(&r.tips).contains(&"caught"));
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
        assert!(!ids(&run(souls.clone()).tips).contains(&"thrown"));
        let mut lost = details();
        for p in lost["participants"].as_array_mut().unwrap() {
            let blue = p["teamId"] == 100;
            p["stats"]["win"] = json!(!blue);
        }
        let g = Game::parse(&lost, Some(&timeline(souls))).unwrap();
        let r = review(&g, 1, &Line::from_game(&g, 1), None, None);
        assert!(ids(&r.tips).contains(&"thrown"), "{:?}", r.tips);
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
        assert!(r.metrics.iter().all(|m| m.id != "cs" && m.id != "vision"));
        assert!(r.tips.is_empty());
    }
}
