//! Os números da partida contra as comparações (`Metric`), os pontos a melhorar e os destaques
//! (`Tip`), o foco e os momentos da linha do tempo que viram pontos.

use super::*;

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
    /// Ouro que isto rendeu (+) ou custou (−), estimado.
    pub gold: Option<f64>,
    /// Quanto mexeu na chance de vitória (0–1; negativo = custou), pelo modelo do `winprob`.
    pub chance: Option<f64>,
    #[serde(skip)]
    pub(super) weight: f64,
}

/// O ponto que mais custou na partida e a regra (gatilho → ação, texto da janela em
/// `review.rule.<rule>`) para a próxima.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Focus {
    /// O id do ponto (`Tip::id`).
    pub tip: &'static str,
    /// O id do ponto ou, se ele é sobre mortes e uma causa se repete nelas, a da causa (`DeathTag`).
    pub rule: &'static str,
    /// Os momentos do ponto (ms); para a métrica de mortes, todas as suas.
    pub times: Vec<i64>,
}

/// Uma causa que aparece em pelo menos tantas mortes de um ponto vira a regra do foco.
const FOCUS_TAG_MIN: usize = 2;

/// O foco: o primeiro de `tips` (já na ordem de `top`). Se ele é sobre mortes (`DEATH_TIPS`) e uma
/// causa aparece em 2 ou mais das mortes dele (as de `times`; para a métrica `deaths`, todas), a
/// regra é a causa mais comum (empate: a ordem de `DeathTag`); senão, a do próprio ponto.
pub(crate) fn focus(tips: &[Tip], deaths: &[Death]) -> Option<Focus> {
    let tip = tips.first()?;
    let mut out = Focus {
        tip: tip.id,
        rule: tip.id,
        times: tip.times.clone(),
    };
    if !DEATH_TIPS.contains(&tip.id) {
        return Some(out);
    }
    let mine: Vec<&Death> = if tip.id == "deaths" {
        out.times = deaths.iter().map(|d| d.t).collect();
        deaths.iter().collect()
    } else {
        deaths.iter().filter(|d| tip.times.contains(&d.t)).collect()
    };
    let best = most_common(DeathTag::ALL, |tag| {
        mine.iter().filter(|d| d.tags.contains(&tag)).count()
    });
    if let Some((tag, _)) = best.filter(|(_, n)| *n >= FOCUS_TAG_MIN) {
        out.rule = tag.id();
    }
    Some(out)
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
    pub(super) fn new(id: &'static str, mine: f64) -> Self {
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
    pub(super) fn base(&self) -> Option<(f64, &'static str)> {
        self.reference
            .map(|x| (x, "reference"))
            .or(self.usual.map(|x| (x, "usual")))
            .or(self.opponent.map(|x| (x, "opponent")))
    }

    pub(super) fn judge(mut self) -> Self {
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

    pub(super) fn tip(&self) -> Option<Tip> {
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
            weight: off.min(1.0) * weight(self.id),
            ..Default::default()
        })
    }
}

pub(super) fn metrics(
    g: &Game,
    me: usize,
    reference: Option<&Reference>,
    usual: Option<&Usual>,
) -> Vec<Metric> {
    let minutes = g.minutes();
    let p = &g.players[me];
    let foe = g.opponent(me).map(|i| &g.players[i]);
    let kp = |x: &Player| g.kill_share(x);
    let share = |x: &Player| g.damage_share(x);
    // Total esperado numa partida desta duração.
    let expected = |s: Stat| reference.and_then(|r| r.averages.expected(s, minutes));
    let mine = |s: Stat| usual.map(|u| u.expected(s));
    let rate = |x: Option<f64>| x.map(|x| x / minutes);
    let support = p.lane == Some(SUPPORT);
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

/// Ouro e chance de vitória de um CS abaixo (ou acima) de `target` ao longo da partida: o ouro das
/// tropas a mais ou a menos (efeito em você: negativo = faltou) e quanto ele mexia na chance no
/// minuto em que mais pesou. `target` `None` = nada a comparar naquele minuto.
pub(super) fn farm_cost(g: &Game, me: usize, target: impl Fn(f64) -> Option<f64>) -> (f64, f64) {
    let team = g.players[me].team;
    let (mut gold, mut prev, mut worst) = (0.0, 0.0, 0.0_f64);
    for f in g.frames.iter().filter(|f| f.t > 0) {
        let short = target(f.t as f64 / 60_000.0).map_or(0.0, |x| x - f.spots[me].cs as f64);
        gold += (short - prev) * minion_gold(f.t);
        prev = short;
        let shift = Shift {
            gold,
            ..Default::default()
        };
        let c = winprob::cost(g, team, f.t, &shift);
        if c.abs() > worst.abs() {
            worst = c;
        }
    }
    (-gold, worst)
}

/// Soma do ouro e da chance das mortes que passam em `f`.
fn deaths_cost(deaths: &[Death], f: impl Fn(&Death) -> bool) -> (Option<f64>, Option<f64>) {
    let list: Vec<_> = deaths.iter().filter(|d| f(d)).collect();
    if list.is_empty() {
        return (None, None);
    }
    (
        Some(-list.iter().map(|d| d.loss.total as f64).sum::<f64>()),
        Some(list.iter().map(|d| d.chance).sum()),
    )
}

/// Ouro e chance de um ponto que vem de uma métrica (CS e mortes; o resto fica sem custo).
pub(super) fn price(g: &Game, me: usize, deaths: &[Death], tip: &mut Tip) {
    match tip.id {
        "cs" => {
            // O total da comparação espalhado pela partida com a forma da curva da rota.
            let lane = g.players[me].lane.unwrap_or(MIDDLE);
            let end = g.minutes();
            let total = tip.target * end;
            let (gold, chance) = farm_cost(g, me, |m| Some(versus::cs_along(total, lane, end, m)));
            (tip.gold, tip.chance) = (Some(gold), Some(chance));
        }
        "deaths" => (tip.gold, tip.chance) = deaths_cost(deaths, |_| true),
        _ => {}
    }
}

/// Pontos que vêm da linha do tempo, com a direção (verdadeiro = a melhorar).
pub(super) fn moments(g: &Game, me: usize, deaths: &[Death], points: &[Point]) -> Vec<(bool, Tip)> {
    let team = g.players[me].team;
    let mut out = Vec::new();
    let bad = |out: &mut Vec<(bool, Tip)>, tip: Tip| out.push((true, tip));
    let times = |f: &dyn Fn(&Death) -> bool| -> Vec<i64> {
        deaths.iter().filter(|d| f(d)).map(|d| d.t).collect()
    };
    let death_tip = |id, value: f64, target: f64, f: &dyn Fn(&Death) -> bool, weight: f64| {
        let (gold, chance) = deaths_cost(deaths, f);
        Tip {
            id,
            value,
            target,
            times: times(f),
            gold,
            chance,
            weight,
            ..Default::default()
        }
    };
    let lane = g.players[me].lane;
    let early = |d: &Death| d.t < EARLY;
    let n = times(&early).len();
    if early_deaths(n, lane) {
        bad(
            &mut out,
            death_tip("earlyDeaths", n as f64, 0.0, &early, 0.7),
        );
    }
    let lost = |d: &Death| d.lost.is_some();
    let n = times(&lost).len() as f64;
    if n > 0.0 {
        bad(
            &mut out,
            death_tip("objectiveDeaths", n, 0.0, &lost, 0.3 + 0.2 * n),
        );
    }
    let caught = |d: &Death| d.caught;
    let n = times(&caught).len();
    if caught_often(n) {
        let (n, total) = (n as f64, deaths.len() as f64);
        bad(
            &mut out,
            death_tip("caught", n, total, &caught, 0.2 + 0.15 * n),
        );
    }
    // A morte que mais custou, com o detalhe dela na janela (achada pelo tempo), se ela já não é o
    // único momento de outro ponto.
    let alone = |t: i64| !out.iter().any(|(_, x): &(bool, Tip)| x.times == [t]);
    if let Some(d) = deaths
        .iter()
        .filter(|d| d.chance <= -COSTLY)
        .min_by(|a, b| a.chance.total_cmp(&b.chance))
        .filter(|d| alone(d.t))
    {
        let one = |x: &Death| x.t == d.t;
        bad(
            &mut out,
            death_tip("costlyDeath", d.loss.total as f64, 0.0, &one, 0.5),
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
        bad(
            &mut out,
            Tip {
                id: "thrown",
                value: win,
                times: vec![t],
                weight: 0.5,
                ..Default::default()
            },
        );
    }
    // Farm que cai depois da fase de rotas (só quem vive de tropas): o custo é o das tropas que o
    // ritmo de antes teria dado.
    if matches!(lane, Some(TOP | MIDDLE | BOTTOM))
        && let (Some(a), Some(b)) = (g.frame_at(15), g.frames.last())
        && b.t >= 24 * 60_000
    {
        let before = a.spots[me].cs as f64 / 15.0;
        let after = (b.spots[me].cs - a.spots[me].cs) as f64 / ((b.t - a.t) as f64 / 60_000.0);
        if before >= 5.0 && after < before * 0.7 {
            let (base, at) = (a.spots[me].cs as f64, a.t as f64 / 60_000.0);
            let (gold, chance) = farm_cost(g, me, |m| (m > at).then_some(base + before * (m - at)));
            bad(
                &mut out,
                Tip {
                    id: "farmDrop",
                    value: after,
                    target: before,
                    gold: Some(gold),
                    chance: Some(chance),
                    weight: 0.45,
                    ..Default::default()
                },
            );
        }
    }
    if g.map == RIFT_MAP && lane != Some(SUPPORT) && g.minutes() >= 20.0 {
        let mine = g.players[me].control_wards;
        let foe = g.opponent(me).map_or(0, |i| g.players[i].control_wards);
        if mine == 0 && foe >= 1 {
            bad(
                &mut out,
                Tip {
                    id: "controlWards",
                    target: foe as f64,
                    weight: 0.25,
                    ..Default::default()
                },
            );
        }
    }
    // Fase de rotas contra o oponente direto: o custo é o da diferença, se não existisse.
    if g.opponent(me).is_some() {
        let diff = |minute, f: fn(&Spot) -> i64| g.vs_opponent_at(me, minute, f)?.1;
        let mut lane_tip = |id, d: Option<i64>, cut: i64, minute: i64, gold_each: f64| {
            if let Some(d) = d.filter(|d| lane_gap(*d as f64, cut)) {
                let gold = d as f64 * gold_each;
                let shift = Shift {
                    gold: -gold,
                    ..Default::default()
                };
                let tip = Tip {
                    id,
                    value: d as f64,
                    gold: Some(gold),
                    chance: Some(winprob::cost(g, team, minute * 60_000, &shift)),
                    weight: 0.35 + 0.15 * (d.abs() as f64 / cut as f64).min(3.0),
                    ..Default::default()
                };
                out.push((d < 0, tip));
            }
        };
        lane_tip("laneGold", diff(15, |s| s.gold), lane_gold(lane), 15, 1.0);
        if let Some(cut) = lane_cs(lane) {
            lane_tip("laneCs", diff(10, |s| s.cs), cut, 10, minion_gold(0));
        }
    }
    out
}
