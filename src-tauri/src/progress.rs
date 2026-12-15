//! Progresso do jogador (gamificação, pedido do usuário em 2026-12-02): o **foco** (1 ou 2 pilares,
//! cada um com uma meta calibrada pela sua própria mediana, que sobe ao bater 3 das 5 últimas),
//! os pilares agora contra antes, conquistas com bronze/prata/ouro, recordes pessoais e, na
//! partida, a meta ao vivo e o aviso de conquista em momento calmo.
//!
//! Tudo é contra você mesmo: nada de nota, nível ou ranking entre jogadores (Riot). Só dados seus:
//! os fatos de cada partida saem da partida e da timeline que o app já lê (`game.rs`, só GET) e
//! ficam no `profile.json` junto da linha dela (`Detail::facts`). Conquistas, recordes e metas são
//! refeitos a cada vez a partir das partidas, na ordem do tempo: do foco só se guarda o pilar e
//! desde quando ele vale.
//!
//! Os pilares dependem da rota (pedido do usuário em 2026-12-10): o caçador não tem fase de rotas
//! contra um oponente direto e o suporte não vive de tropas (`Pillar::fits`), e a fase de rotas do
//! suporte se mede pelo ouro aos 15 (`Pillar::metric_in`). As conquistas vêm de um catálogo de fora
//! (`achievements.rs`, repositório `lobby-companion-achievements`).

mod facts;
mod live;

pub use facts::*;
pub use live::*;

use crate::achievements::Catalog;
use crate::profile::Line;
use crate::scout::{JUNGLE, SUPPORT};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

const MINUTE: i64 = 60_000;
/// Partidas por janela de comparação (as últimas contra as de antes).
const WINDOW: usize = 20;
/// Com menos que isto não há mediana.
const MIN_MEDIAN: usize = 3;
/// A meta sobe ao bater `RAISE_HITS` das `RAISE_OF` últimas tentativas.
const RAISE_HITS: usize = 3;
const RAISE_OF: usize = 5;
const WEEK: i64 = 7 * 86_400_000;
const WEEKS: i64 = 8;
pub const MAX_FOCUS: usize = 2;

/// A lane de uma rota guardada ("support" → 4).
fn lane_of(lane: Option<&str>) -> Option<usize> {
    crate::scout::lane_index(lane?)
}

// ---------------------------------------------------------------- pilares e medidas

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Pillar {
    #[default]
    Farm,
    Lane,
    Vision,
    /// Controle de mapa: detectoras compradas + sentinelas varridas.
    Control,
    Objectives,
    Early,
    Mid,
    Late,
    Ganks,
    Map,
}

impl Pillar {
    pub const ALL: [Self; 10] = [
        Self::Farm,
        Self::Lane,
        Self::Vision,
        Self::Control,
        Self::Objectives,
        Self::Early,
        Self::Mid,
        Self::Late,
        Self::Ganks,
        Self::Map,
    ];

    /// A medida do pilar na tela de progresso.
    pub fn metric(self) -> Metric {
        match self {
            Self::Farm => Metric::CsMin,
            Self::Lane => Metric::CsDiff10,
            Self::Vision => Metric::VisionMin,
            Self::Control => Metric::MapControl,
            Self::Objectives => Metric::EpicShare,
            Self::Early => Metric::Kp14,
            Self::Mid => Metric::GoldMid,
            Self::Late => Metric::DeathsLate,
            Self::Ganks => Metric::LaneTakedowns15,
            Self::Map => Metric::Caught,
        }
    }

    /// A medida da meta do foco: a do pilar, menos no farm (CS aos 10, que dá para acompanhar na
    /// partida e fecha num momento certo).
    pub fn goal_metric(self) -> Metric {
        self.goal_metric_in(None)
    }

    /// O pilar vale na rota (`scout::LANES`; sem rota, todos). O caçador não tem fase de rotas
    /// contra um oponente direto (o CS dele contra o outro caçador já aparece no farm e o que ele
    /// faz nas rotas, nos ganks) e o suporte não vive de tropas: sem o farm.
    pub fn fits(self, lane: Option<usize>) -> bool {
        !matches!(
            (self, lane),
            (Self::Lane, Some(JUNGLE)) | (Self::Farm, Some(SUPPORT))
        )
    }

    /// Os pilares de uma rota, na ordem de `ALL`.
    pub fn of_lane(lane: Option<usize>) -> Vec<Self> {
        Self::ALL.into_iter().filter(|p| p.fits(lane)).collect()
    }

    /// A medida do pilar na rota: a fase de rotas do suporte é o ouro aos 15 contra o oponente (o
    /// CS não é dele, como na análise).
    pub fn metric_in(self, lane: Option<usize>) -> Metric {
        match (self, lane) {
            (Self::Lane, Some(SUPPORT)) => Metric::GoldDiff15,
            (p, _) => p.metric(),
        }
    }

    /// A medida da meta do foco na rota.
    pub fn goal_metric_in(self, lane: Option<usize>) -> Metric {
        match self {
            Self::Farm => Metric::Cs10,
            p => p.metric_in(lane),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Metric {
    CsMin,
    Cs10,
    CsDiff10,
    VisionMin,
    MapControl,
    EpicShare,
    Kp14,
    Kp,
    GoldMid,
    GoldDiff15,
    DeathsLate,
    LaneTakedowns15,
    Caught,
}

impl Metric {
    pub fn lower_better(self) -> bool {
        matches!(self, Self::DeathsLate | Self::Caught)
    }

    /// O valor numa partida (`None` = não se aplica a ela).
    pub fn of(self, f: &Facts) -> Option<f64> {
        Some(match self {
            Self::CsMin => f.cs_min,
            Self::Cs10 => f.cs10?,
            Self::CsDiff10 => f.cs_diff10?,
            Self::VisionMin => f.vision_min,
            Self::MapControl => (f.control_wards + f.wards_killed) as f64,
            Self::EpicShare => {
                if f.team_epics == 0 {
                    return None;
                }
                f.epics_near as f64 / f.team_epics as f64
            }
            Self::Kp14 => f.kp14?,
            Self::Kp => f.kp,
            Self::GoldMid => f.gold_mid?,
            Self::GoldDiff15 => f.gold_diff15?,
            Self::DeathsLate => f.deaths_late? as f64,
            Self::LaneTakedowns15 => f.takedowns15 as f64,
            Self::Caught => f.caught as f64,
        })
    }

    /// Quanto a meta anda de cada vez (sempre positivo; o sentido vem de `lower_better`).
    fn step(self, base: f64) -> f64 {
        match self {
            Self::Cs10 => (base.abs() * 0.06).max(3.0),
            Self::CsMin => 0.3,
            Self::CsDiff10 => 4.0,
            Self::VisionMin => 0.1,
            Self::MapControl | Self::LaneTakedowns15 | Self::DeathsLate | Self::Caught => 1.0,
            Self::EpicShare | Self::Kp14 | Self::Kp => 0.05,
            Self::GoldMid | Self::GoldDiff15 => 200.0,
        }
    }

    /// Arredonda para a precisão que a tela mostra.
    fn round(self, x: f64) -> f64 {
        let unit = match self {
            Self::CsMin => 0.1,
            Self::VisionMin => 0.05,
            Self::EpicShare | Self::Kp14 | Self::Kp => 0.01,
            Self::GoldMid | Self::GoldDiff15 => 50.0,
            _ => 1.0,
        };
        (x / unit).round() * unit
    }

    pub(super) fn hit(self, value: f64, target: f64) -> bool {
        if self.lower_better() {
            value <= target + 1e-9
        } else {
            value >= target - 1e-9
        }
    }

    /// A meta seguinte a partir de `from` (menor é melhor: desce, sem passar de zero).
    fn raise(self, from: f64) -> f64 {
        let next = if self.lower_better() {
            (from - self.step(from)).max(0.0)
        } else {
            from + self.step(from)
        };
        self.round(next)
    }
}

fn median(v: &[f64]) -> Option<f64> {
    if v.len() < MIN_MEDIAN {
        return None;
    }
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    let n = s.len();
    Some(if n % 2 == 1 {
        s[n / 2]
    } else {
        f64::midpoint(s[n / 2 - 1], s[n / 2])
    })
}

// ---------------------------------------------------------------- conquistas
// O catálogo (degraus, regras e textos) vem de `achievements.rs`.

/// Recordes pessoais (o melhor valor numa partida).
const RECORDS: [Metric; 5] = [
    Metric::Cs10,
    Metric::CsMin,
    Metric::VisionMin,
    Metric::Kp,
    Metric::GoldDiff15,
];

fn medal(steps: &[f64; 3], value: f64) -> u8 {
    steps.iter().filter(|s| value >= **s - 1e-9).count() as u8
}

// ---------------------------------------------------------------- o que a janela recebe

/// Um pilar do foco e desde quando ele vale (o que fica guardado no `profile.json`).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct FocusChoice {
    pub pillar: Pillar,
    /// Milissegundos desde 1970: partidas a partir daqui contam para a meta.
    pub since: i64,
    /// Escolhido pelo app (o jogador não mexeu).
    pub suggested: bool,
    /// Rota da meta (a mais jogada nas 20 últimas do Rift quando o foco foi escolhido): a base vem
    /// das partidas nela, e uma partida em outra rota não é tentativa. `None` (arquivos de antes) =
    /// todas as rotas.
    pub lane: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PillarStat {
    pub id: Pillar,
    pub metric: Metric,
    pub lower_better: bool,
    pub now: Option<f64>,
    pub before: Option<f64>,
    pub reference: Option<f64>,
    pub series: Vec<f64>,
    /// Quanto a meta desta medida anda de cada vez (`Metric::step`): a régua do "mudou".
    pub step: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Try {
    pub game: i64,
    pub value: f64,
    pub hit: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Goal {
    pub pillar: Pillar,
    pub metric: Metric,
    pub lower_better: bool,
    pub target: f64,
    pub start: f64,
    pub step: u32,
    pub tries: Vec<Try>,
    pub suggested: bool,
    /// Rota da meta (`FocusChoice::lane`).
    pub lane: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Achievement {
    pub id: String,
    pub pillar: Option<Pillar>,
    pub medal: u8,
    pub steps: [f64; 3],
    pub value: f64,
    pub live: bool,
    pub unlocked: Option<i64>,
    pub game: Option<i64>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PersonalBest {
    pub id: Metric,
    pub champion: Option<i64>,
    pub value: f64,
    pub game: i64,
    pub t: i64,
    pub before: Option<f64>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Week {
    pub from: i64,
    pub hit: u32,
    pub tried: u32,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    pub focus: Vec<Goal>,
    pub pillars: Vec<PillarStat>,
    pub achievements: Vec<Achievement>,
    pub records: Vec<PersonalBest>,
    pub weeks: Vec<Week>,
    pub streak: u32,
    pub best_streak: u32,
    pub games: usize,
    /// O pilar que o app sugere para o foco (`suggest`).
    pub suggested: Pillar,
    /// A rota dos pilares (a mais jogada nas 20 últimas do Rift, `main_lane`): cada rota tem os
    /// seus (`Pillar::of_lane`), e os números são só das partidas nela. `None` = todas.
    pub lane: Option<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GameGoal {
    pub pillar: Pillar,
    pub metric: Metric,
    pub lower_better: bool,
    pub target: f64,
    pub value: f64,
    pub hit: bool,
    /// A meta subiu por causa desta partida.
    pub raised: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Unlocked {
    pub id: String,
    pub medal: u8,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GamePillar {
    pub id: Pillar,
    pub metric: Metric,
    pub lower_better: bool,
    pub value: f64,
    pub median: f64,
    /// A régua do "mudou" (`Metric::step`).
    pub step: f64,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GameProgress {
    pub goals: Vec<GameGoal>,
    pub unlocked: Vec<Unlocked>,
    pub records: Vec<PersonalBest>,
    pub pillars: Vec<GamePillar>,
    pub streak: u32,
}

// ---------------------------------------------------------------- contas

/// Conquista enquanto as partidas passam: valor, medalha e (quando, partida) da última subida.
type AchState = (f64, u8, Option<(i64, i64)>);

/// Suas partidas do Rift com os fatos, da mais velha para a mais nova.
fn chronological(games: &[Line]) -> Vec<(&Line, &Facts)> {
    let mut list: Vec<(&Line, &Facts)> = games
        .iter()
        .filter(|g| g.counts_with_lane())
        .filter_map(|g| Some((g, g.facts()?)))
        .collect();
    list.sort_by_key(|(g, _)| (g.created, g.id));
    list
}

/// Estado de uma meta enquanto as partidas passam.
struct GoalRun {
    choice: FocusChoice,
    metric: Metric,
    start: Option<f64>,
    target: Option<f64>,
    step: u32,
    /// Tentativas desde a última subida.
    tries: Vec<Try>,
}

impl GoalRun {
    fn new(choice: &FocusChoice, list: &[(&Line, &Facts)]) -> Self {
        let metric = choice
            .pillar
            .goal_metric_in(lane_of(choice.lane.as_deref()));
        let before: Vec<_> = list
            .iter()
            .filter(|(g, _)| g.created < choice.since)
            .collect();
        let values = |same_lane: bool| -> Vec<f64> {
            before
                .iter()
                .filter(|(g, _)| !same_lane || choice.lane.as_ref() == Some(&g.lane))
                .filter_map(|(_, f)| metric.of(f))
                .collect()
        };
        // Com a rota, a base é a das partidas nela; com menos de 3, todas.
        let mut prior = values(choice.lane.is_some());
        if prior.len() < MIN_MEDIAN {
            prior = values(false);
        }
        let start = median(&prior[prior.len().saturating_sub(WINDOW)..]);
        Self {
            choice: choice.clone(),
            metric,
            start,
            target: start.map(|s| metric.raise(s)),
            step: 1,
            tries: Vec::new(),
        }
    }

    /// Uma partida depois do começo da meta: devolve a tentativa (ou `None`, se a partida só
    /// serviu de base porque ainda não havia mediana).
    fn play(&mut self, line: &Line, f: &Facts) -> Option<GameGoal> {
        if line.created < self.choice.since {
            return None;
        }
        // Em outra rota a meta não se aplica: não é tentativa nem mexe na sequência.
        if self.choice.lane.as_ref().is_some_and(|l| *l != line.lane) {
            return None;
        }
        let value = self.metric.of(f)?;
        let Some(target) = self.target else {
            self.start = Some(value);
            self.target = Some(self.metric.raise(value));
            return None;
        };
        let hit = self.metric.hit(value, target);
        self.tries.push(Try {
            game: line.id,
            value,
            hit,
        });
        let last = &self.tries[self.tries.len().saturating_sub(RAISE_OF)..];
        let raised = last.iter().filter(|t| t.hit).count() >= RAISE_HITS;
        if raised {
            self.target = Some(self.metric.raise(target));
            self.step += 1;
            self.tries.clear();
        }
        Some(GameGoal {
            pillar: self.choice.pillar,
            metric: self.metric,
            lower_better: self.metric.lower_better(),
            target,
            value,
            hit,
            raised,
        })
    }

    fn view(&self) -> Option<Goal> {
        Some(Goal {
            pillar: self.choice.pillar,
            metric: self.metric,
            lower_better: self.metric.lower_better(),
            target: self.target?,
            start: self.start?,
            step: self.step,
            tries: self.tries[self.tries.len().saturating_sub(RAISE_OF)..].to_vec(),
            suggested: self.choice.suggested,
            lane: self.choice.lane.clone(),
        })
    }
}

/// O progresso inteiro e o que cada partida trouxe. `games` como no `Account` (da mais nova para a
/// mais velha); `reference_cs`: CS por minuto do próximo elo, se a tela inicial já calculou;
/// `catalog`: as conquistas (`achievements::current()`).
pub fn compute(
    games: &[Line],
    focus: &[FocusChoice],
    reference_cs: Option<f64>,
    now: i64,
    catalog: &Catalog,
) -> (Progress, HashMap<i64, GameProgress>) {
    let list = chronological(games);
    let main = main_lane(games);
    let main_index = lane_of(main.as_deref());
    let mut per_game: HashMap<i64, GameProgress> = HashMap::new();
    let mut runs: Vec<GoalRun> = focus.iter().map(|c| GoalRun::new(c, &list)).collect();
    let (mut streak, mut best_streak) = (0u32, 0u32);
    // Por conquista: valor e medalha atuais, quando e em que partida subiu.
    let mut ach: Vec<AchState> = vec![(0.0, 0, None); catalog.list.len()];
    let mut best: HashMap<Metric, (f64, &Line, Option<f64>)> = HashMap::new();
    let mut tried: Vec<(i64, bool)> = Vec::new();
    for (i, (line, f)) in list.iter().enumerate() {
        let mut out = GameProgress {
            goals: runs.iter_mut().filter_map(|r| r.play(line, f)).collect(),
            ..Default::default()
        };
        if !out.goals.is_empty() {
            let hit = out.goals.iter().any(|g| g.hit);
            streak = if hit { streak + 1 } else { 0 };
            best_streak = best_streak.max(streak);
            tried.push((line.created, hit));
        }
        out.streak = streak;
        let facts = crate::achievements::row(f);
        for (def, state) in catalog.list.iter().zip(ach.iter_mut()) {
            state.0 = def.rule.next(state.0, &facts, f64::from(best_streak));
            let m = medal(&def.steps, state.0);
            if m > state.1 {
                state.1 = m;
                state.2 = Some((line.created, line.id));
                out.unlocked.push(Unlocked {
                    id: def.id.clone(),
                    medal: m,
                });
            }
        }
        for metric in RECORDS {
            let Some(v) = metric.of(f) else { continue };
            match best.get(&metric) {
                Some((b, _, _)) if v <= *b => {}
                Some((b, _, _)) => {
                    let before = Some(*b);
                    best.insert(metric, (v, line, before));
                    out.records.push(record(metric, v, line, before));
                }
                None => {
                    best.insert(metric, (v, line, None));
                }
            }
        }
        // Contra as partidas de antes na mesma rota (uma de suporte não se compara com as medianas
        // de quem joga no meio); com menos de 3 nela, as 20 de antes em todas.
        let same: Vec<&Facts> = list[..i]
            .iter()
            .rev()
            .filter(|(g, _)| g.lane == line.lane)
            .take(WINDOW)
            .map(|(_, g)| *g)
            .collect();
        let earlier: Vec<&Facts> = if same.len() >= MIN_MEDIAN {
            same
        } else {
            list[i.saturating_sub(WINDOW)..i]
                .iter()
                .map(|(_, g)| *g)
                .collect()
        };
        // Os pilares da rota da partida.
        let lane = lane_of(Some(&line.lane));
        out.pillars = Pillar::of_lane(lane)
            .into_iter()
            .filter_map(|p| {
                let metric = p.metric_in(lane);
                let value = metric.of(f)?;
                let prior: Vec<f64> = earlier.iter().filter_map(|g| metric.of(g)).collect();
                let median = median(&prior)?;
                Some(GamePillar {
                    id: p,
                    metric,
                    lower_better: metric.lower_better(),
                    value,
                    median,
                    step: metric.step(median),
                })
            })
            .collect();
        per_game.insert(line.id, out);
    }
    // Os pilares da rota mais jogada, só com as partidas nela: as rotas não se misturam.
    let in_main: Vec<&Facts> = list
        .iter()
        .filter(|(g, _)| main.as_ref().is_none_or(|m| *m == g.lane))
        .map(|(_, f)| *f)
        .collect();
    let pillars: Vec<PillarStat> = Pillar::of_lane(main_index)
        .into_iter()
        .map(|p| {
            let metric = p.metric_in(main_index);
            let values: Vec<f64> = in_main.iter().filter_map(|f| metric.of(f)).collect();
            let n = values.len();
            let last = &values[n.saturating_sub(WINDOW)..];
            let prior = &values[n.saturating_sub(2 * WINDOW)..n.saturating_sub(WINDOW)];
            let (now, before) = (
                median(last),
                (prior.len() >= 5).then(|| median(prior)).flatten(),
            );
            PillarStat {
                id: p,
                metric,
                lower_better: metric.lower_better(),
                now,
                before,
                reference: reference_cs.filter(|_| p == Pillar::Farm),
                series: last.to_vec(),
                step: metric.step(before.or(now).unwrap_or(0.0)),
            }
        })
        .collect();
    let achievements = catalog
        .list
        .iter()
        .zip(&ach)
        .map(|(def, (value, m, when))| Achievement {
            id: def.id.clone(),
            pillar: def.pillar,
            medal: *m,
            steps: def.steps,
            value: *value,
            live: def.live,
            unlocked: when.map(|w| w.0),
            game: when.map(|w| w.1),
        })
        .collect();
    let records = if list.len() >= MIN_MEDIAN {
        RECORDS
            .iter()
            .filter_map(|m| {
                best.get(m)
                    .map(|(v, line, before)| record(*m, *v, line, *before))
            })
            .collect()
    } else {
        Vec::new()
    };
    let weeks = (0..WEEKS)
        .map(|i| {
            let from = now - (WEEKS - i) * WEEK;
            let inside: Vec<_> = tried
                .iter()
                .filter(|(t, _)| *t >= from && *t < from + WEEK)
                .collect();
            Week {
                from,
                hit: inside.iter().filter(|(_, h)| *h).count() as u32,
                tried: inside.len() as u32,
            }
        })
        .collect();
    let progress = Progress {
        focus: runs.iter().filter_map(GoalRun::view).collect(),
        suggested: suggest(&pillars),
        pillars,
        achievements,
        records,
        weeks,
        streak,
        best_streak,
        games: list.len(),
        lane: main,
    };
    (progress, per_game)
}

fn record(id: Metric, value: f64, line: &Line, before: Option<f64>) -> PersonalBest {
    PersonalBest {
        id,
        champion: Some(line.champion).filter(|c| *c > 0),
        value,
        game: line.id,
        t: line.created,
        before,
    }
}

/// O pilar que o app sugere: o farm se o seu CS/min está abaixo do próximo elo; senão o que mais
/// piorou (últimas 20 contra as 20 de antes); sem histórico, visão.
///
/// "Piorou" se mede em passos da meta da medida (`Metric::step`), não em fração: a diferença de CS
/// aos 10 indo de +2 para −1 seria −150% e é ruído, enquanto o CS/min de 7,0 para 6,3 (−10%) é queda
/// de verdade. Só conta quem caiu pelo menos um passo inteiro.
pub fn suggest(pillars: &[PillarStat]) -> Pillar {
    if let Some(p) = pillars.iter().find(|p| p.id == Pillar::Farm)
        && let (Some(now), Some(r)) = (p.now, p.reference)
        && now < r * 0.95
    {
        return Pillar::Farm;
    }
    pillars
        .iter()
        .filter_map(|p| {
            let (now, before) = (p.now?, p.before?);
            let sign = if p.lower_better { -1.0 } else { 1.0 };
            Some(((now - before) * sign / p.step.max(1e-9), p.id))
        })
        .filter(|(steps, _)| *steps <= -1.0 + 1e-9)
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map_or(Pillar::Vision, |(_, p)| p)
}

/// A rota mais jogada nas 20 últimas do Rift (`games` da mais nova para a mais velha; empate: a
/// mais recente).
pub fn main_lane(games: &[Line]) -> Option<String> {
    let mut count: Vec<(&str, usize)> = Vec::new();
    for g in games.iter().filter(|g| g.counts_with_lane()).take(WINDOW) {
        match count.iter_mut().find(|(l, _)| *l == g.lane) {
            Some(c) => c.1 += 1,
            None => count.push((&g.lane, 1)),
        }
    }
    let top = count.iter().map(|c| c.1).max()?;
    count
        .iter()
        .find(|c| c.1 == top)
        .map(|(l, _)| (*l).to_string())
}

/// O pilar do foco existe na rota dele (sem rota guardada, nos focos de antes: na mais jogada agora,
/// `main`).
pub fn focus_fits(c: &FocusChoice, main: Option<&str>) -> bool {
    c.pillar.fits(lane_of(c.lane.as_deref().or(main)))
}

/// Foco novo: os pilares que ficam guardam desde quando valem (e a rota); os novos começam agora,
/// na rota `lane`.
pub fn choose(
    old: &[FocusChoice],
    pillars: &[Pillar],
    now: i64,
    lane: Option<&str>,
) -> Vec<FocusChoice> {
    let mut out: Vec<FocusChoice> = Vec::new();
    for p in pillars {
        if out.iter().any(|c| c.pillar == *p) || out.len() >= MAX_FOCUS {
            continue;
        }
        out.push(match old.iter().find(|c| c.pillar == *p) {
            Some(c) => FocusChoice {
                suggested: false,
                ..c.clone()
            },
            None => FocusChoice {
                pillar: *p,
                since: now,
                suggested: false,
                lane: lane.map(str::to_string),
            },
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::achievements::tests::fixture;
    use crate::game::{Game, Objective, RIFT_MAP, Zone};
    use crate::live;
    use crate::profile::Detail;

    fn line(id: i64, created: i64, f: Facts) -> Line {
        Line {
            id,
            created,
            map: RIFT_MAP,
            lane: "jungle".into(),
            champion: 31,
            detail: Some(Detail {
                facts: Some(f),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    fn cs(v: f64) -> Facts {
        Facts {
            cs10: Some(v),
            cs_min: v / 10.0,
            ..Default::default()
        }
    }

    /// Da mais nova para a mais velha, como no `Account`.
    fn games(values: &[f64]) -> Vec<Line> {
        let mut out: Vec<Line> = values
            .iter()
            .enumerate()
            .map(|(i, v)| line(i as i64 + 1, (i as i64 + 1) * 1000, cs(*v)))
            .collect();
        out.reverse();
        out
    }

    /// Partida inventada: você é o caçador azul (índice 1), oponente no índice 6.
    fn game() -> Game {
        use crate::game::{Frame, Kill, Player, Spot, Taken};
        let mut players: Vec<Player> = (0..10)
            .map(|i| Player {
                pid: i + 1,
                team: if i < 5 { 100 } else { 200 },
                champion: 10 + i,
                lane: Some((i % 5) as usize),
                ..Default::default()
            })
            .collect();
        let me = &mut players[1];
        (
            me.cs,
            me.vision,
            me.kills,
            me.control_wards,
            me.wards_killed,
            me.multi,
            me.win,
        ) = (150, 30, 1, 3, 4, 2, true);
        players[0].kills = 1;
        // (minuto, seu CS, seu ouro, ouro do oponente, onde você está)
        let frames = [
            (0, 0, 500, 500, (500.0, 500.0)),
            (10, 62, 4000, 3500, (7000.0, 7000.0)),
            (14, 80, 5500, 5000, (7000.0, 7000.0)),
            (15, 85, 6000, 5200, (9866.0, 4414.0)),
            (20, 110, 8000, 7600, (9866.0, 4414.0)),
            (25, 130, 10000, 9000, (7000.0, 7000.0)),
        ];
        Game {
            map: RIFT_MAP,
            duration: 30 * 60,
            players,
            frames: frames
                .iter()
                .map(|&(m, cs, gold, foe, (x, y))| Frame {
                    t: m * MINUTE,
                    spots: (0..10)
                        .map(|i| Spot {
                            cs: if i == 1 { cs } else { 0 },
                            gold: match i {
                                1 => gold,
                                6 => foe,
                                _ => 1000,
                            },
                            x: if i == 1 { x } else { 7000.0 },
                            y: if i == 1 { y } else { 7000.0 },
                            ..Default::default()
                        })
                        .collect(),
                })
                .collect(),
            kills: vec![
                // Gank no topo aos 5 (primeiro abate da partida) e assistência no meio aos 12.
                Kill {
                    t: 5 * MINUTE,
                    killer: Some(1),
                    victim: 5,
                    assists: vec![],
                    x: 1500.0,
                    y: 9000.0,
                },
                Kill {
                    t: 12 * MINUTE,
                    killer: Some(0),
                    victim: 6,
                    assists: vec![1],
                    x: 7000.0,
                    y: 7000.0,
                },
            ],
            objectives: vec![Taken {
                t: 16 * MINUTE,
                kind: Objective::Dragon,
                team: 100,
                x: 9900.0,
                y: 4400.0,
            }],
            ..Default::default()
        }
    }

    #[test]
    fn facts_from_a_game() {
        let f = facts(&game(), 1).unwrap();
        assert_eq!(
            (f.cs_min, f.cs10, f.cs_diff10),
            (5.0, Some(62.0), Some(62.0))
        );
        assert_eq!((f.vision_min, f.control_wards + f.wards_killed), (1.0, 7));
        assert!(f.first_blood);
        assert_eq!((f.takedowns10, f.takedowns15), (1, 2));
        assert_eq!(f.kp14, Some(1.0));
        assert_eq!((f.team_epics, f.epics_near, f.dragons_near), (1, 1, 1));
        assert_eq!((f.deaths15, f.deaths_late), (0, Some(0)));
        // Ouro contra o oponente: +500 aos 14, +1000 aos 25.
        assert_eq!(f.gold_mid, Some(500.0));
        assert_eq!(f.gold_diff15, Some(800.0));
        // As mortes vêm sempre (vazia = nenhuma), para o plano não ler a partida de novo, com a
        // versão de agora. Sem pontos a melhorar (sem morrer e à frente do oponente), sem foco.
        assert!(f.deaths_log.is_some());
        assert_eq!((f.v, &f.focus), (FACTS_V, &None));
        // Com mortes cedo que bastam para um ponto, ele é o foco (a regra do `review::focus`).
        let mut g = game();
        g.kills.extend((1..=4).map(|m| crate::game::Kill {
            t: m * MINUTE,
            killer: Some(6),
            victim: 1,
            assists: vec![],
            x: 7000.0,
            y: 7000.0,
        }));
        g.kills.sort_by_key(|k| k.t);
        let f = facts(&g, 1).unwrap();
        let deaths = crate::review::deaths(&g, 1);
        let want = crate::review::plain_focus(&g, 1, &deaths).map(|f| f.rule.to_string());
        assert!(want.is_some());
        assert_eq!(f.focus, want);
        // Fora do Rift ou sem a timeline: nada.
        let mut g = game();
        g.frames.clear();
        assert!(facts(&g, 1).is_none());
    }

    #[test]
    fn deaths_are_kept_from_your_side_of_the_map() {
        use crate::review::{Death, DeathKind, DeathTag};
        let d = Death {
            t: 125_400,
            zone: Zone::River,
            x: 1000.4,
            y: 2000.0,
            kind: DeathKind::Ganked,
            level: 3,
            killers: vec![1, 2],
            allies: 1,
            caught: true,
            lost: Some(Objective::Dragon),
            loss: Default::default(),
            chance: -0.02,
            tags: vec![DeathTag::BeforeObjective, DeathTag::Greedy],
            gold: Some(1450),
        };
        let blue = DeathFact::of(&d, 100);
        assert_eq!(blue.tags, d.tags);
        assert_eq!((blue.t, blue.x, blue.y), (125, 1000, 2000));
        assert_eq!(
            (blue.zone, blue.kind, blue.allies),
            (Zone::River, DeathKind::Ganked, 1)
        );
        assert_eq!(blue.lost, Some(Objective::Dragon));
        // Do vermelho: espelhada, a base dele embaixo à esquerda (a zona já vem do ponto de vista).
        let red = DeathFact::of(&d, 200);
        assert_eq!((red.x, red.y), (13800, 12900));
        // Vai e volta pelo `profile.json`, sem os campeões de quem matou.
        let text = serde_json::to_string(&red).unwrap();
        assert!(!text.contains("killers") && !text.contains("1450"));
        assert!(
            text.contains(r#""tags":["beforeObjective","greedy"]"#),
            "{text}"
        );
        assert_eq!(serde_json::from_str::<DeathFact>(&text).unwrap(), red);
        // Sem causa, o campo nem é gravado; gravada antes delas, vem vazia.
        let plain = DeathFact {
            tags: vec![],
            ..red
        };
        let text = serde_json::to_string(&plain).unwrap();
        assert!(!text.contains("tags"));
        assert_eq!(serde_json::from_str::<DeathFact>(&text).unwrap(), plain);
    }

    #[test]
    fn facts_saved_before_the_deaths_have_none() {
        // Fatos gravados antes do campo: `None` (o `fill` lê a partida de novo).
        let old: Facts = serde_json::from_str(r#"{"csMin": 6.5, "deaths": 3}"#).unwrap();
        assert_eq!((old.cs_min, &old.deaths_log), (6.5, &None));
        // Sem versão: 0 (o `fill` lê de novo); sem as mortes e sem foco, os campos nem são gravados.
        assert_eq!((old.v, &old.focus), (0, &None));
        let text = serde_json::to_string(&old).unwrap();
        assert!(!text.contains("deathsLog") && !text.contains("focus"));
        let new = Facts {
            deaths_log: Some(vec![]),
            focus: Some("revenge".into()),
            v: FACTS_V,
            ..old.clone()
        };
        let back: Facts = serde_json::from_str(&serde_json::to_string(&new).unwrap()).unwrap();
        assert_eq!(back, new);
    }

    #[test]
    fn goal_starts_from_your_median_and_rises_after_three_of_five() {
        // 5 partidas antes do foco (mediana 50) e 5 depois.
        let list = games(&[48.0, 50.0, 52.0, 49.0, 51.0, 54.0, 60.0, 56.0, 58.0, 70.0]);
        let focus = [FocusChoice {
            pillar: Pillar::Farm,
            since: 5500,
            suggested: false,
            lane: None,
        }];
        let (p, per) = compute(&list, &focus, None, 20_000, &fixture());
        let g = &p.focus[0];
        assert_eq!(g.start, 50.0);
        // 50 + 3 (6% de 50, no mínimo 3) = 53; 54, 60 e 56 batem: sobe para 56 na 3ª.
        assert_eq!(per[&8].goals[0].target, 53.0);
        assert!(per[&8].goals[0].raised);
        assert_eq!(g.target, 56.0);
        assert_eq!(g.step, 2);
        // Depois da subida, a lista recomeça: 58 e 70 contra 56.
        assert_eq!(
            g.tries.iter().map(|t| t.hit).collect::<Vec<_>>(),
            [true, true]
        );
    }

    /// Da mais nova para a mais velha: (rota, CS aos 10) na ordem em que foram jogadas.
    fn in_lanes(values: &[(&str, f64)]) -> Vec<Line> {
        let mut out: Vec<Line> = values
            .iter()
            .enumerate()
            .map(|(i, (lane, v))| Line {
                lane: (*lane).into(),
                ..line(i as i64 + 1, (i as i64 + 1) * 1000, cs(*v))
            })
            .collect();
        out.reverse();
        out
    }

    #[test]
    fn game_pillars_compare_with_same_lane() {
        let (m, s) = ("middle", "top");
        let list = in_lanes(&[
            (m, 70.0),
            (m, 70.0),
            (m, 70.0),
            (s, 20.0),
            (s, 20.0),
            (s, 20.0),
            (s, 20.0),
            (s, 20.0),
            (m, 66.0),
        ]);
        let (_, per) = compute(&list, &[], None, 20_000, &fixture());
        let farm = |id: i64| {
            per[&id]
                .pillars
                .iter()
                .find(|p| p.id == Pillar::Farm)
                .unwrap()
                .median
        };
        // A primeira do topo não tem 3 do topo antes: contra todas (as do meio).
        assert_eq!(farm(4), 7.0);
        // Com 3 do topo antes, só contra elas.
        assert_eq!(farm(7), 2.0);
        // A do meio contra as do meio (todas juntas dariam 2,0).
        assert_eq!(farm(9), 7.0);
    }

    #[test]
    fn each_lane_has_its_own_pillars() {
        let all = Pillar::of_lane(None);
        assert_eq!(all, Pillar::ALL);
        let jungle = Pillar::of_lane(Some(JUNGLE));
        let support = Pillar::of_lane(Some(SUPPORT));
        assert!(!jungle.contains(&Pillar::Lane) && jungle.contains(&Pillar::Farm));
        assert!(!support.contains(&Pillar::Farm) && support.contains(&Pillar::Lane));
        assert_eq!(Pillar::of_lane(Some(0)), Pillar::ALL);
        // A fase de rotas do suporte é o ouro aos 15; a meta do farm continua o CS aos 10.
        assert_eq!(Pillar::Lane.metric_in(Some(SUPPORT)), Metric::GoldDiff15);
        assert_eq!(Pillar::Lane.metric_in(Some(2)), Metric::CsDiff10);
        assert_eq!(Pillar::Farm.goal_metric_in(Some(2)), Metric::Cs10);
        // Sem rota (focos de antes), a medida de sempre.
        assert_eq!(Pillar::Lane.goal_metric(), Metric::CsDiff10);
    }

    #[test]
    fn pillars_follow_the_main_lane() {
        let gold = |v: f64| Facts {
            gold_diff15: Some(v),
            ..cs(20.0)
        };
        let mut list: Vec<Line> = (1..=6)
            .map(|i| Line {
                lane: "support".into(),
                ..line(i, i * 1000, gold(i as f64 * 100.0))
            })
            .collect();
        list.push(Line {
            lane: "middle".into(),
            ..line(7, 7000, cs(80.0))
        });
        list.reverse();
        let (p, per) = compute(&list, &[], None, 20_000, &fixture());
        assert_eq!(p.lane.as_deref(), Some("support"));
        assert!(p.pillars.iter().all(|x| x.id != Pillar::Farm));
        let lane = p.pillars.iter().find(|x| x.id == Pillar::Lane).unwrap();
        assert_eq!(lane.metric, Metric::GoldDiff15);
        // Só as partidas de suporte (a do meio não entra na série).
        assert_eq!(lane.series, [100.0, 200.0, 300.0, 400.0, 500.0, 600.0]);
        // A partida do meio tem os pilares do meio.
        assert!(per[&7].pillars.iter().any(|x| x.id == Pillar::Farm));
        assert!(per[&6].pillars.iter().all(|x| x.id != Pillar::Farm));
        // O app não sugere um pilar que a rota não tem.
        assert!(p.suggested.fits(Some(SUPPORT)));
    }

    #[test]
    fn support_goal_on_laning_is_gold_at_fifteen() {
        let mut list: Vec<Line> = (1..=8)
            .map(|i| Line {
                lane: "support".into(),
                ..line(
                    i,
                    i * 1000,
                    Facts {
                        gold_diff15: Some(if i <= 4 { 0.0 } else { 300.0 }),
                        ..Default::default()
                    },
                )
            })
            .collect();
        list.reverse();
        let focus = choose(&[], &[Pillar::Lane], 4500, Some("support"));
        let (p, _) = compute(&list, &focus, None, 20_000, &fixture());
        let g = &p.focus[0];
        assert_eq!((g.metric, g.start), (Metric::GoldDiff15, 0.0));
        // Meta 200 batida 3 vezes: subiu para 400.
        assert_eq!((g.step, g.target), (2, 400.0));
    }

    /// Três do meio e duas de suporte antes do foco (6000); depois, meio, suporte, meio.
    fn mixed() -> Vec<Line> {
        let (m, s) = ("middle", "support");
        in_lanes(&[
            (m, 48.0),
            (s, 10.0),
            (m, 50.0),
            (s, 12.0),
            (m, 52.0),
            (m, 54.0),
            (s, 10.0),
            (m, 55.0),
        ])
    }

    #[test]
    fn off_role_game_is_not_a_try() {
        let list = mixed();
        assert_eq!(main_lane(&list).as_deref(), Some("middle"));
        let focus = choose(&[], &[Pillar::Farm], 5500, main_lane(&list).as_deref());
        let (p, per) = compute(&list, &focus, None, 20_000, &fixture());
        let g = &p.focus[0];
        // Base: as do meio (mediana 50; com as de suporte seria 48). Meta 53: as duas do meio batem.
        assert_eq!((g.start, g.lane.as_deref()), (50.0, Some("middle")));
        assert_eq!(g.tries.len(), 2);
        // A de suporte não é tentativa nem mexe na sequência.
        assert!(per[&7].goals.is_empty());
        assert_eq!((per[&6].streak, per[&7].streak, per[&8].streak), (1, 1, 2));
        assert_eq!(p.weeks.iter().map(|w| w.tried).sum::<u32>(), 2);
    }

    #[test]
    fn focus_without_lane_fits_by_the_main_lane() {
        let old: FocusChoice =
            serde_json::from_str(r#"{"pillar":"farm","since":5500,"suggested":true}"#).unwrap();
        assert!(!focus_fits(&old, Some("support")));
        assert!(focus_fits(&old, Some("middle")));
        assert!(focus_fits(&old, None));
        // Com a rota guardada, vale a dela.
        let mid = FocusChoice {
            lane: Some("middle".into()),
            ..old
        };
        assert!(focus_fits(&mid, Some("support")));
    }

    #[test]
    fn old_focus_without_lane_counts_every_lane() {
        // Como estava no `profile.json` antes da rota.
        let old: FocusChoice =
            serde_json::from_str(r#"{"pillar":"farm","since":5500,"suggested":true}"#).unwrap();
        assert_eq!(old.lane, None);
        let (p, per) = compute(&mixed(), &[old], None, 20_000, &fixture());
        // Base de todas as rotas (48) e a de suporte é tentativa errada, que quebra a sequência.
        assert_eq!(p.focus[0].start, 48.0);
        assert_eq!(p.focus[0].tries.len(), 3);
        assert!(!per[&7].goals[0].hit);
        assert_eq!(p.streak, 1);
    }

    #[test]
    fn achievements_unlock_in_order_with_date() {
        let list = games(&[55.0, 61.0, 72.0]);
        let (p, per) = compute(&list, &[], None, 10_000, &fixture());
        let a = p.achievements.iter().find(|a| a.id == "cs10").unwrap();
        assert_eq!((a.medal, a.value, a.game), (2, 72.0, Some(3)));
        assert_eq!(
            per[&2].unlocked,
            vec![Unlocked {
                id: "cs10".into(),
                medal: 1
            }]
        );
        assert_eq!(
            per[&3].unlocked[0],
            Unlocked {
                id: "cs10".into(),
                medal: 2
            }
        );
    }

    #[test]
    fn records_remember_the_previous_best() {
        let list = games(&[55.0, 61.0, 58.0, 66.0]);
        let (p, per) = compute(&list, &[], None, 10_000, &fixture());
        let r = p.records.iter().find(|r| r.id == Metric::Cs10).unwrap();
        assert_eq!((r.value, r.before, r.game), (66.0, Some(61.0), 4));
        assert!(per[&3].records.is_empty());
        assert_eq!(per[&2].records[0].before, Some(55.0));
    }

    #[test]
    fn lower_is_better_goes_down_but_not_below_zero() {
        assert_eq!(Metric::Caught.raise(1.0), 0.0);
        assert_eq!(Metric::Caught.raise(0.0), 0.0);
        assert!(Metric::Caught.hit(0.0, 0.0));
        assert!(!Metric::Caught.hit(1.0, 0.0));
    }

    #[test]
    fn suggestion_prefers_farm_below_the_next_tier() {
        let stat = |id, now, before, reference| PillarStat {
            id,
            metric: Pillar::metric(id),
            lower_better: false,
            now: Some(now),
            before: Some(before),
            reference,
            series: Vec::new(),
            step: Pillar::metric(id).step(before),
        };
        let farm_low = [
            stat(Pillar::Farm, 6.0, 6.0, Some(7.0)),
            stat(Pillar::Vision, 0.8, 1.0, None),
        ];
        assert_eq!(suggest(&farm_low), Pillar::Farm);
        let farm_ok = [
            stat(Pillar::Farm, 7.0, 7.0, Some(7.0)),
            stat(Pillar::Vision, 0.8, 1.0, None),
        ];
        assert_eq!(suggest(&farm_ok), Pillar::Vision);
    }

    #[test]
    fn suggest_ignores_noise_on_signed_metrics() {
        let stat = |id, now, before| PillarStat {
            id,
            metric: Pillar::metric(id),
            lower_better: Pillar::metric(id).lower_better(),
            now: Some(now),
            before: Some(before),
            reference: None,
            series: Vec::new(),
            step: Pillar::metric(id).step(before),
        };
        // Diferença de CS aos 10 de +2 para −1 (−150% na conta antiga) e 0 → 1 pego sozinho (−100%)
        // são ruído; o CS/min de 7,0 para 6,3 caiu mais de dois passos.
        let list = [
            stat(Pillar::Lane, -1.0, 2.0),
            stat(Pillar::Farm, 6.3, 7.0),
            stat(Pillar::Vision, 1.0, 1.0),
        ];
        assert_eq!(suggest(&list), Pillar::Farm);
        // Nada caiu um passo inteiro: visão.
        let calm = [
            stat(Pillar::Lane, -1.0, 2.0),
            stat(Pillar::Farm, 6.9, 7.0),
            stat(Pillar::Early, 0.47, 0.5),
            stat(Pillar::Ganks, 2.5, 3.0),
        ];
        assert_eq!(suggest(&calm), Pillar::Vision);
        // Menor é melhor: mais vezes pego conta como queda, e ganha de quem caiu menos.
        let caught = [stat(Pillar::Map, 2.0, 0.0), stat(Pillar::Farm, 6.7, 7.0)];
        assert_eq!(suggest(&caught), Pillar::Map);
    }

    #[test]
    fn choose_keeps_old_start_and_limits_to_two() {
        let old = [FocusChoice {
            pillar: Pillar::Farm,
            since: 10,
            suggested: true,
            lane: None,
        }];
        let out = choose(&old, &[Pillar::Farm, Pillar::Vision, Pillar::Map], 99, None);
        assert_eq!(out.len(), 2);
        assert_eq!(
            (out[0].pillar, out[0].since, out[0].suggested),
            (Pillar::Farm, 10, false)
        );
        assert_eq!((out[1].pillar, out[1].since), (Pillar::Vision, 99));
    }

    fn me(cs: u32, kills: u32, deaths: u32) -> live::Player {
        live::Player {
            alias: "Chogath".into(),
            team: live::Team::Order,
            position: "JUNGLE".into(),
            items: Vec::new(),
            cs,
            kills,
            deaths,
            assists: 0,
            ward_score: 0.0,
            dead: false,
            spells: [String::new(), String::new()],
            hidden: false,
            level: 1,
        }
    }

    fn plan() -> LivePlan {
        LivePlan {
            goals: vec![(Metric::Cs10, 62.0)],
            achievements: [
                ("cs10", 58.0, 0, [60.0, 70.0, 80.0]),
                ("multi", 2.0, 1, [2.0, 3.0, 4.0]),
                ("cleanLane", 0.0, 0, [1.0, 5.0, 15.0]),
            ]
            .into_iter()
            .map(|(id, base, medal, steps)| LiveAchievement {
                id: id.into(),
                base,
                medal,
                steps,
                rule: fixture()
                    .list
                    .into_iter()
                    .find(|d| d.id == id)
                    .unwrap()
                    .rule,
            })
            .collect(),
            best_cs10: Some(64.0),
            ..Default::default()
        }
    }

    fn input(time: f64, p: &live::Player, health: f64) -> LiveInput<'_> {
        LiveInput {
            time,
            me: p,
            team: vec![p],
            foe: None,
            health: Some(health),
            first_blood: false,
            gold: 0.0,
        }
    }

    #[test]
    fn opened_mid_game_does_not_close_what_it_did_not_see() {
        let mut l = Live::new(plan());
        let (g, _) = l.tick(&input(700.0, &me(80, 3, 0), 500.0));
        assert!(g.is_none());
        assert!(l.queue.is_empty());
    }

    #[test]
    fn goal_closes_at_ten_and_toasts_wait_for_a_calm_moment() {
        let mut l = Live::new(plan());
        let p = me(40, 0, 0);
        let (g, toast) = l.tick(&input(300.0, &p, 1000.0));
        let g = g.unwrap();
        // 40 CS em 5 min na selva: ritmo de 81 aos 10 (pela curva da rota).
        assert_eq!((g.state, g.pace.round()), ("ahead", 81.0));
        assert!(toast.is_none());
        // Aos 10 min, levando dano: meta batida, conquista e recorde na fila, nada na tela.
        let p = me(66, 0, 0);
        let (g, toast) = l.tick(&input(600.0, &p, 900.0));
        assert_eq!(g.unwrap().state, "hit");
        assert!(toast.is_none());
        // Calmo 5 s depois: o primeiro aviso aparece; o seguinte só depois de 150 s.
        let (_, toast) = l.tick(&input(605.0, &p, 900.0));
        assert_eq!(toast.unwrap().kind, "achievement");
        let (_, toast) = l.tick(&input(611.0, &p, 900.0));
        assert!(toast.is_none());
        let (_, toast) = l.tick(&input(760.0, &p, 900.0));
        assert_eq!(toast.unwrap().kind, "record");
        // A meta fechada some da tela depois de um minuto.
        let (g, _) = l.tick(&input(700.0, &p, 900.0));
        assert!(g.is_none());
    }

    #[test]
    fn cs_pace_follows_the_lane_curve() {
        let at = |position: &str, time: f64, cs: u32| {
            let mut p = me(cs, 0, 0);
            p.position = position.into();
            let g = Live::new(plan()).tick(&input(time, &p, 500.0)).0.unwrap();
            (g.state, g.pace.round())
        };
        // Topo, 28 CS aos 5: no caminho de 64 aos 10 (a reta desde o zero dizia 56, "atrás").
        assert_eq!(at("TOP", 300.0, 28), ("ahead", 64.0));
        // Antes do primeiro ponto medido da curva não há projeção: nem atrás nem à frente.
        assert_eq!(at("TOP", 180.0, 14).0, "early");
        // Atrás de verdade continua atrás: 30 CS aos 7 no topo dão 46 aos 10.
        assert_eq!(at("TOP", 420.0, 30), ("behind", 46.0));
        // Sem a posição (treino, personalizada): a reta de antes.
        assert_eq!(at("", 300.0, 28), ("behind", 56.0));
        assert_eq!(at("", 180.0, 14), ("behind", 47.0));
    }

    #[test]
    fn live_goal_only_in_its_lane() {
        let lane_plan = || LivePlan {
            lanes: [(Metric::Cs10, 1)].into_iter().collect(),
            ..plan()
        };
        // Meta da selva numa partida de suporte: nem aparece nem fecha.
        let mut sup = me(40, 0, 0);
        sup.position = "UTILITY".into();
        let mut l = Live::new(lane_plan());
        assert!(l.tick(&input(300.0, &sup, 500.0)).0.is_none());
        sup.cs = 66;
        l.tick(&input(600.0, &sup, 500.0));
        assert!(l.closed.is_empty());
        // Na selva, vale.
        let mut l = Live::new(lane_plan());
        assert!(l.tick(&input(300.0, &me(40, 0, 0), 500.0)).0.is_some());
    }

    #[test]
    fn kill_participation_without_team_kills_has_no_data() {
        let plan = || LivePlan {
            goals: vec![(Metric::Kp14, 0.5)],
            ..Default::default()
        };
        let mut l = Live::new(plan());
        let p = me(50, 0, 0);
        assert!(l.tick(&input(800.0, &p, 500.0)).0.is_none());
        assert!(l.tick(&input(840.0, &p, 500.0)).0.is_none());
        // O primeiro abate do time depois dos 14 não fecha a meta atrasada.
        let p = me(52, 1, 0);
        assert!(l.tick(&input(850.0, &p, 500.0)).0.is_none());
        assert!(l.closed.is_empty() && l.queue.is_empty());
        // Time com abates e você fora deles: aí sim é meta errada.
        let mut l = Live::new(plan());
        let (p, ally) = (me(50, 0, 0), me(40, 2, 0));
        let team = |time| LiveInput {
            team: vec![&p, &ally],
            ..input(time, &p, 500.0)
        };
        assert_eq!(l.tick(&team(800.0)).0.map(|g| g.state), Some("behind"));
        let g = l.tick(&team(840.0)).0.unwrap();
        assert_eq!((g.state, g.value), ("missed", 0.0));
    }

    #[test]
    fn multikill_counts_kills_close_together() {
        let mut l = Live::new(plan());
        l.tick(&input(90.0, &me(0, 0, 0), 500.0));
        l.tick(&input(100.0, &me(0, 1, 0), 500.0));
        // Duplo: a medalha de bronze já era sua.
        assert!(l.tick(&input(105.0, &me(0, 2, 0), 500.0)).1.is_none());
        let (_, toast) = l.tick(&input(109.0, &me(0, 3, 0), 500.0));
        assert_eq!(toast.map(|t| (t.id, t.medal)), Some(("multi".into(), 2)));
    }

    #[test]
    fn clean_lane_counts_at_fifteen_without_deaths() {
        let mut l = Live::new(plan());
        l.tick(&input(890.0, &me(100, 0, 0), 500.0));
        let (_, toast) = l.tick(&input(900.0, &me(100, 0, 0), 500.0));
        assert_eq!(toast.map(|t| t.id), Some("cleanLane".into()));
        let mut l = Live::new(plan());
        l.tick(&input(890.0, &me(100, 0, 1), 500.0));
        assert!(l.tick(&input(900.0, &me(100, 0, 1), 500.0)).1.is_none());
        assert!(l.queue.is_empty());
    }

    #[test]
    fn rule_shows_once_at_the_start_and_stays_longer() {
        let ruled = || LivePlan {
            rule: Some(crate::review::RuleId::Cause(
                crate::review::DeathTag::Greedy,
            )),
            ..plan()
        };
        let p = me(0, 0, 0);
        let mut l = Live::new(ruled());
        // Antes dos 0:20, nada; aos 0:20, calmo na fonte: a regra.
        assert!(l.tick(&input(5.0, &p, 600.0)).1.is_none());
        let (_, toast) = l.tick(&input(20.0, &p, 600.0));
        let toast = toast.unwrap();
        assert_eq!((toast.kind, toast.id.as_str()), ("rule", "greedy"));
        // Fica `SHOW_RULE` (10 s), mais que os 5 s dos outros, e não volta.
        assert!(l.tick(&input(29.0, &p, 600.0)).1.is_some());
        assert!(l.tick(&input(30.0, &p, 600.0)).1.is_none());
        assert!(l.tick(&input(400.0, &p, 600.0)).1.is_none());
        // Levando dano aos 0:20: espera o momento calmo.
        let mut l = Live::new(ruled());
        l.tick(&input(18.0, &p, 600.0));
        assert!(l.tick(&input(20.0, &p, 500.0)).1.is_none());
        assert!(l.tick(&input(24.0, &p, 500.0)).1.is_none());
        assert_eq!(
            l.tick(&input(25.0, &p, 500.0)).1.map(|t| t.kind),
            Some("rule")
        );
        // Vem antes de um aviso que já estava na fila.
        let mut l = Live::new(ruled());
        l.queue.push_back(LiveToast {
            kind: "record",
            id: "cs10".into(),
            medal: 3,
            value: 1.0,
        });
        assert_eq!(
            l.tick(&input(20.0, &p, 600.0)).1.map(|t| t.kind),
            Some("rule")
        );
        // Aberto com a partida andando (depois de 1:30) ou sem regra ativa: nada.
        let mut l = Live::new(ruled());
        l.tick(&input(95.0, &p, 600.0));
        assert!(l.queue.is_empty() && l.shown.is_none());
        let mut l = Live::new(plan());
        assert!(l.tick(&input(20.0, &p, 600.0)).1.is_none());
    }

    #[test]
    fn pocket_counts_gold_held_while_alive() {
        let mut k = Pocket::default();
        // Ouro guardado desde os 3:00: aos 4:59 ainda não, aos 5:00 sim.
        k.step(180.0, POCKET_GOLD, false);
        k.step(299.0, 1500.0, false);
        assert!(!k.ready(299.0));
        k.step(300.0, 1500.0, false);
        assert!(k.ready(300.0));
        k.shown(300.0);
        // Um aviso a cada `POCKET_GAP`.
        k.step(539.0, 1500.0, false);
        assert!(!k.ready(539.0));
        k.step(540.0, 1500.0, false);
        assert!(k.ready(540.0));
        // Gastar zera a contagem; morrer também.
        let mut k = Pocket::default();
        k.step(200.0, 1400.0, false);
        k.step(300.0, 200.0, false);
        k.step(310.0, 1400.0, false);
        k.step(400.0, 1400.0, false);
        assert!(!k.ready(400.0) && k.holding());
        k.step(420.0, 1400.0, true);
        assert!(!k.holding());
        k.step(421.0, 1400.0, false);
        assert!(!k.ready(540.0));
        // Nunca nos primeiros 3 min, nem com a contagem cheia.
        let mut k = Pocket::default();
        k.step(0.0, 5000.0, false);
        assert!(!k.ready(179.0) && k.ready(180.0));
    }

    #[test]
    fn gold_toast_in_a_calm_moment_and_gone_when_you_spend() {
        let mut l = Live::new(plan());
        let p = me(0, 0, 0);
        let rich = |time, health| LiveInput {
            gold: 1450.4,
            ..input(time, &p, health)
        };
        l.tick(&rich(200.0, 900.0));
        // 2 min depois, levando dano: espera; calmo, avisa com o ouro de agora.
        assert!(l.tick(&rich(320.0, 800.0)).1.is_none());
        let toast = l.tick(&rich(325.0, 800.0)).1.unwrap();
        assert_eq!((toast.kind, toast.value, toast.medal), ("gold", 1450.0, 0));
        // Gastou: o aviso sai antes dos 5 s.
        assert!(l.tick(&input(327.0, &p, 800.0)).1.is_none());
        // Os acontecimentos da fila vêm antes do ouro.
        let mut l = Live::new(plan());
        l.tick(&rich(200.0, 900.0));
        l.queue.push_back(LiveToast {
            kind: "record",
            id: "cs10".into(),
            medal: 3,
            value: 1.0,
        });
        assert_eq!(
            l.tick(&rich(320.0, 900.0)).1.map(|t| t.kind),
            Some("record")
        );
    }
}
