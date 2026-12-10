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

use crate::achievements::{Catalog, Rule};
use crate::game::{Game, MIRROR, Objective, RIFT_MAP, Zone, zone};
use crate::live;
use crate::profile::Line;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};

const MINUTE: i64 = 60_000;
/// Partidas por janela de comparação (as últimas contra as de antes).
const WINDOW: usize = 20;
/// Com menos que isto não há mediana.
const MIN_MEDIAN: usize = 3;
/// A meta sobe ao bater `RAISE_HITS` das `RAISE_OF` últimas tentativas.
const RAISE_HITS: usize = 3;
const RAISE_OF: usize = 5;
/// Distância (unidades do mapa) até o covil para "estava perto" de um monstro épico.
const NEAR_PIT: f64 = 2500.0;
/// Covis do dragão e do barão (o arauto, as larvas e o Atakhan ficam no do barão ou perto).
const PITS: [(f64, f64); 2] = [(9866.0, 4414.0), (5007.0, 10471.0)];
const WEEK: i64 = 7 * 86_400_000;
const WEEKS: i64 = 8;
pub const MAX_FOCUS: usize = 2;
/// Lanes em `scout::LANES` (topo, selva, meio, atirador, suporte) com pilares próprios.
const JUNGLE: usize = 1;
const SUPPORT: usize = 4;

/// A lane de uma rota guardada ("support" → 4).
fn lane_of(lane: Option<&str>) -> Option<usize> {
    crate::scout::lane_index(lane?)
}

// ---------------------------------------------------------------- fatos de uma partida

/// O que uma partida sua no Rift diz para o progresso (só números seus e do seu time).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Facts {
    pub cs_min: f64,
    pub cs10: Option<f64>,
    /// Contra o oponente de rota.
    pub cs_diff10: Option<f64>,
    pub gold_diff15: Option<f64>,
    pub vision_min: f64,
    /// Sentinelas de controle compradas e sentinelas destruídas (`visionWardsBoughtInGame`,
    /// `wardsKilled`): o uso da lente em si não vem em lugar nenhum, só o resultado.
    pub control_wards: i64,
    pub wards_killed: i64,
    /// Monstros épicos que o seu time pegou e quantos com você perto do covil.
    pub team_epics: i64,
    pub epics_near: i64,
    pub dragons_near: i64,
    /// Participação em abates (0 a 1) na partida e até os 14.
    pub kp: f64,
    pub kp14: Option<f64>,
    /// Quanto a diferença de ouro com o oponente mudou dos 14 aos 25.
    pub gold_mid: Option<f64>,
    pub deaths: i64,
    pub deaths15: i64,
    /// `None` = a partida acabou antes dos 25.
    pub deaths_late: Option<i64>,
    /// Abates e assistências em rota (a sua não conta: para quem não é caçador, rotação) antes
    /// dos 10 e dos 15.
    pub takedowns10: i64,
    pub takedowns15: i64,
    /// Mortes com 2+ inimigos e nenhum aliado perto (`review::deaths`).
    pub caught: i64,
    pub first_blood: bool,
    pub multi: i64,
    /// Ouro do seu time menos o do inimigo aos 20.
    pub team_gold20: Option<f64>,
    pub win: bool,
    /// As suas mortes na partida (`review::deaths`), para o plano da seleção (`history.rs`).
    /// `None` = fatos gravados antes deste campo (o `fill` lê a partida de novo). Lista, não número:
    /// as conquistas não a enxergam (`achievements::row`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deaths_log: Option<Vec<DeathFact>>,
    /// A regra do foco da partida (`review::Focus::rule`), para a fase 3 ("cumpriu o plano?").
    /// Texto: as conquistas não o enxergam (`achievements::row`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub focus: Option<String>,
    /// Em derrota: a fase em que o ouro do time mais caiu (`review::lost_phase`); `None` em vitória.
    /// Os campos daqui para baixo não são fatos de conquista (`achievements::NOT_FACTS`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lost_phase: Option<crate::review::GamePhase>,
    /// Lutas do seu time e objetivos épicos do inimigo sem você (`review::missed`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub missed_fights: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub missed_objectives: Option<usize>,
    /// A regra ativa antes da partida (`history::active_rule`) e se ela foi cumprida
    /// (`history::kept`; `None` = não dá para conferir pelos fatos). Refeitos de todas as partidas
    /// sempre que os fatos de alguma mudam (`history::settle`): a regra de uma depende das mais velhas.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rule_kept: Option<bool>,
    /// Versão dos fatos (`FACTS_V`); 0 = gravados antes dela. O `fill` lê de novo as partidas com
    /// versão mais velha (`career::to_fill`). Não é fato de conquista (`achievements::row`).
    pub v: u8,
}

/// Versão atual dos fatos: 5 = um ninho de larvas conta como um objetivo sem você; 4 = com a fase
/// da derrota e o que aconteceu sem você (fase 3); 3 =
/// causas recalibradas com as mortes do usuário (2026-12-10); 2 = com as causas de cada morte
/// (`DeathFact::tags`) e o foco (`Facts::focus`); 1 nunca foi gravado (os fatos com `deaths_log`,
/// da fase 2, ficam com 0).
pub const FACTS_V: u8 = 5;

/// Uma morte sua, do seu ponto de vista: a posição espelhada no time vermelho (a sua base sempre
/// embaixo à esquerda, como a zona, que já é do ponto de vista do time).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DeathFact {
    /// Segundos desde o início.
    pub t: i64,
    pub x: i32,
    pub y: i32,
    pub zone: Zone,
    pub kind: crate::review::DeathKind,
    /// Aliados por perto.
    pub allies: usize,
    /// Monstro épico que o inimigo pegou logo depois.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lost: Option<Objective>,
    /// As causas (`review::DeathTag`); vazio = nenhuma ou fatos de antes delas (`Facts::v`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<crate::review::DeathTag>,
}

impl DeathFact {
    /// A morte de quem jogava no time `team` (100 = azul).
    pub fn of(d: &crate::review::Death, team: i64) -> Self {
        let (x, y) = if team == 100 {
            (d.x, d.y)
        } else {
            (MIRROR.0 - d.x, MIRROR.1 - d.y)
        };
        Self {
            t: d.t / 1000,
            x: x.round() as i32,
            y: y.round() as i32,
            zone: d.zone,
            kind: d.kind,
            allies: d.allies,
            lost: d.lost,
            tags: d.tags.clone(),
        }
    }
}

/// Rota de cada lane do Rift (`LANES`: topo, selva, meio, atirador, suporte).
fn lane_zone(lane: usize) -> Option<Zone> {
    match lane {
        0 => Some(Zone::Top),
        2 => Some(Zone::Middle),
        3 | 4 => Some(Zone::Bottom),
        _ => None,
    }
}

/// Os fatos de uma partida sua. `None` fora do Rift, refeita ou sem a timeline.
pub fn facts(g: &Game, me: usize) -> Option<Facts> {
    let p = g.players.get(me)?;
    let lane = p.lane?;
    if g.map != RIFT_MAP || g.remake || g.frames.is_empty() {
        return None;
    }
    let team = p.team;
    let minutes = g.minutes();
    let foe = g.opponent(me);
    let at = |minute: i64, f: fn(&crate::game::Spot) -> i64| -> Option<(f64, Option<f64>)> {
        let spots = &g.frame_at(minute)?.spots;
        let mine = f(&spots[me]) as f64;
        Some((mine, foe.map(|i| mine - f(&spots[i]) as f64)))
    };
    let cs10 = at(10, |s| s.cs);
    let mine = |k: &crate::game::Kill| k.killer == Some(me) || k.assists.contains(&me);
    let ally_kill = |k: &crate::game::Kill| k.killer.is_some_and(|i| g.players[i].team == team);
    let before = |t: i64| g.kills.iter().filter(move |k| k.t < t);
    let team14 = before(14 * MINUTE).filter(|k| ally_kill(k)).count();
    let mine14 = before(14 * MINUTE)
        .filter(|k| ally_kill(k) && mine(k))
        .count();
    let own = lane_zone(lane);
    let roam = |k: &&crate::game::Kill| {
        mine(k)
            && matches!(zone(k.x, k.y, team), z @ (Zone::Top | Zone::Middle | Zone::Bottom) if Some(z) != own)
    };
    let near = |t: i64| {
        g.position(me, t).is_some_and(|(x, y)| {
            PITS.iter()
                .any(|(px, py)| (x - px).hypot(y - py) <= NEAR_PIT)
        })
    };
    let epics: Vec<_> = g
        .objectives
        .iter()
        .filter(|o| o.kind.epic() && o.team == team)
        .collect();
    let my_deaths = |from: i64, to: i64| {
        g.kills
            .iter()
            .filter(|k| k.victim == me && (from..to).contains(&k.t))
            .count() as i64
    };
    let sign = if team == 100 { 1.0 } else { -1.0 };
    let gold_at = |m: i64| at(m, |s| s.gold).and_then(|x| x.1);
    let deaths = crate::review::deaths(g, me);
    let missed = crate::review::missed(g, me);
    let missed_n = |kind| missed.iter().filter(|m| m.kind == kind).count();
    Some(Facts {
        cs_min: p.cs as f64 / minutes,
        cs10: cs10.map(|x| x.0),
        cs_diff10: cs10.and_then(|x| x.1),
        gold_diff15: gold_at(15),
        vision_min: p.vision as f64 / minutes,
        control_wards: p.control_wards,
        wards_killed: p.wards_killed,
        team_epics: epics.len() as i64,
        epics_near: epics.iter().filter(|o| near(o.t)).count() as i64,
        dragons_near: epics
            .iter()
            .filter(|o| matches!(o.kind, Objective::Dragon | Objective::Elder) && near(o.t))
            .count() as i64,
        kp: {
            let kills: i64 = g
                .players
                .iter()
                .filter(|x| x.team == team)
                .map(|x| x.kills)
                .sum();
            (p.kills + p.assists) as f64 / kills.max(1) as f64
        },
        kp14: (team14 > 0).then(|| mine14 as f64 / team14 as f64),
        gold_mid: gold_at(25).zip(gold_at(14)).map(|(b, a)| b - a),
        deaths: p.deaths,
        deaths15: my_deaths(0, 15 * MINUTE),
        deaths_late: (g.duration >= 25 * 60).then(|| my_deaths(25 * MINUTE, i64::MAX)),
        takedowns10: before(10 * MINUTE).filter(roam).count() as i64,
        takedowns15: before(15 * MINUTE).filter(roam).count() as i64,
        caught: deaths.iter().filter(|d| d.caught).count() as i64,
        first_blood: g.kills.first().is_some_and(|k| k.killer == Some(me)),
        multi: p.multi,
        team_gold20: g.frame_at(20).map(|_| g.team_diff(20 * MINUTE).0 * sign),
        win: p.win,
        deaths_log: Some(deaths.iter().map(|d| DeathFact::of(d, team)).collect()),
        focus: crate::review::plain_focus(g, me, &deaths).map(|f| f.rule.to_string()),
        lost_phase: crate::review::game_lost_phase(g, me),
        missed_fights: Some(missed_n(crate::review::MissedKind::Fight)),
        missed_objectives: Some(missed_n(crate::review::MissedKind::Objective)),
        // A regra depende das partidas mais velhas: quem guarda a linha refaz (`history::settle`).
        rule: None,
        rule_kept: None,
        v: FACTS_V,
    })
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

    fn hit(self, value: f64, target: f64) -> bool {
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
        .filter(|g| !g.remake && g.rift())
        .filter_map(|g| Some((g, g.detail.as_ref()?.facts.as_ref()?)))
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
    for g in games.iter().filter(|g| !g.remake && g.rift()).take(WINDOW) {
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

// ---------------------------------------------------------------- na partida

/// A meta do foco na partida (`Frame.goal`).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LiveGoal {
    pub metric: Metric,
    pub lower_better: bool,
    pub target: f64,
    pub value: f64,
    /// Segundos em que a meta fecha (CS aos 10 = 600); `None` = no fim da partida.
    pub until: Option<f64>,
    /// Projeção no ritmo de agora (o valor final, quando fechou; o valor de agora, sem projeção).
    pub pace: f64,
    /// "ahead" | "behind" | "hit" | "missed" | "early" (cedo demais para projetar).
    pub state: &'static str,
}

/// Um aviso na fila do overlay (`Frame.toast`).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LiveToast {
    /// "achievement" | "record" | "goal" | "rule" (`id` = a regra, `review.rule.<id>`) | "gold"
    /// (`value` = o ouro no bolso).
    pub kind: &'static str,
    pub id: String,
    pub medal: u8,
    pub value: f64,
}

/// O que a partida precisa saber do seu progresso (tirado no começo dela).
#[derive(Debug, Clone, Default)]
pub struct LivePlan {
    goals: Vec<(Metric, f64)>,
    /// Rota de cada meta que tem uma (`scout::lane_index`): em outra, ela não aparece nem fecha.
    lanes: HashMap<Metric, usize>,
    /// Conquistas que acendem na partida, na ordem do catálogo.
    achievements: Vec<LiveAchievement>,
    best_cs10: Option<f64>,
    /// A regra ativa para esta partida (`career::live_rule`): vira um aviso no começo dela.
    pub rule: Option<&'static str>,
}

/// Uma conquista que acende na partida: o valor de antes dela, a medalha de agora e a regra.
#[derive(Debug, Clone)]
struct LiveAchievement {
    id: String,
    base: f64,
    medal: u8,
    steps: [f64; 3],
    rule: Rule,
}

impl LivePlan {
    pub fn of(p: &Progress, catalog: &Catalog) -> Self {
        Self {
            goals: p.focus.iter().map(|g| (g.metric, g.target)).collect(),
            lanes: p
                .focus
                .iter()
                .filter_map(|g| Some((g.metric, crate::scout::lane_index(g.lane.as_deref()?)?)))
                .collect(),
            achievements: p
                .achievements
                .iter()
                .filter(|a| a.live)
                .filter_map(|a| {
                    let def = catalog.list.iter().find(|d| d.id == a.id)?;
                    Some(LiveAchievement {
                        id: a.id.clone(),
                        base: a.value,
                        medal: a.medal,
                        steps: a.steps,
                        rule: def.rule.clone(),
                    })
                })
                .collect(),
            best_cs10: p
                .records
                .iter()
                .find(|r| r.id == Metric::Cs10)
                .map(|r| r.value),
            rule: None,
        }
    }
}

/// O que o laço do overlay passa a cada segundo (já sem nomes).
pub struct LiveInput<'a> {
    pub time: f64,
    pub me: &'a live::Player,
    /// Seu time (você incluído) e o oponente da sua rota, se a posição veio.
    pub team: Vec<&'a live::Player>,
    pub foe: Option<&'a live::Player>,
    pub health: Option<f64>,
    /// Já houve o primeiro abate da partida (evento `FirstBlood`).
    pub first_blood: bool,
    /// Ouro na sua mochila (`activePlayer.currentGold`, o que você vê na loja).
    pub gold: f64,
}

/// Fica no ar por este tempo; entre dois avisos, no mínimo `GAP_TOAST`.
const SHOW: f64 = 5.0;
const GAP_TOAST: f64 = 150.0;
/// O aviso da regra é texto (uma frase): fica mais tempo.
const SHOW_RULE: f64 = 10.0;
/// A regra entra na fila a partir deste tempo de jogo (você ainda na fonte, comprando)...
const RULE_AT: f64 = 20.0;
/// ... se o app viu a partida antes deste (aberto depois, a partida já andou: nada de regra).
const RULE_LATE: f64 = 90.0;
/// Ouro no bolso: a partir deste ouro na mochila (o mesmo corte da causa de morte `greedy`)...
pub const POCKET_GOLD: f64 = crate::review::GREEDY_GOLD as f64;
/// ... por este tempo seguido (s), com você vivo ...
pub const POCKET_TIME: f64 = 120.0;
/// ... no máximo um aviso a cada este tempo (s) ...
pub const POCKET_GAP: f64 = 240.0;
/// ... e nunca antes deste tempo de jogo (s): o ouro do começo.
pub const POCKET_START: f64 = 180.0;
/// Sem perder vida há este tempo = momento calmo.
const CALM: f64 = 5.0;
/// Abates com até este intervalo contam como abate múltiplo.
const MULTI_GAP: f64 = 10.0;
/// Uma meta que fechou fica na tela por este tempo antes da próxima.
const CLOSED_SHOWN: f64 = 60.0;

#[derive(Debug, Default)]
pub struct Live {
    plan: LivePlan,
    /// Relógio do jogo na primeira volta: o app aberto no meio da partida não fecha metas nem
    /// conta abates de antes.
    start: Option<f64>,
    kills: u32,
    last_kill: Option<f64>,
    burst: u32,
    first_blood: bool,
    cs10: Option<f64>,
    cs_diff10: Option<f64>,
    /// Já passou dos 14 min (a participação só se olha uma vez, com ou sem dado).
    seen14: bool,
    clean15: bool,
    deaths25: Option<u32>,
    /// Os fatos desta partida que já se sabem (o mesmo nome de `Facts`), para as conquistas.
    facts: serde_json::Map<String, serde_json::Value>,
    /// Quando cada meta fechou e como.
    closed: HashMap<Metric, (f64, f64, bool)>,
    queue: VecDeque<LiveToast>,
    shown: Option<(LiveToast, f64)>,
    last_shown: Option<f64>,
    health: Option<f64>,
    hurt: f64,
    /// A regra já entrou na fila (ou não vai entrar).
    rule_done: bool,
    pocket: Pocket,
}

/// Ouro no bolso (função pura, `Live::tick` passa um segundo de cada vez): conta há quanto tempo o
/// ouro da mochila está em `POCKET_GOLD` ou mais com você vivo. Gastar (cair abaixo) ou morrer zera
/// a contagem (morto, você volta na base).
#[derive(Debug, Default)]
pub struct Pocket {
    since: Option<f64>,
    last: Option<f64>,
}

impl Pocket {
    pub fn step(&mut self, t: f64, gold: f64, dead: bool) {
        if dead || gold < POCKET_GOLD {
            self.since = None;
        } else if self.since.is_none() {
            self.since = Some(t);
        }
    }

    /// Ainda com o ouro parado (um aviso na tela some quando você gasta ou morre).
    pub fn holding(&self) -> bool {
        self.since.is_some()
    }

    /// Hora do aviso: `POCKET_TIME` seguidos, depois de `POCKET_START` e `POCKET_GAP` depois do último.
    pub fn ready(&self, t: f64) -> bool {
        t >= POCKET_START
            && self.since.is_some_and(|s| t - s >= POCKET_TIME)
            && self.last.is_none_or(|l| t - l >= POCKET_GAP)
    }

    pub fn shown(&mut self, t: f64) {
        self.last = Some(t);
    }
}

impl Live {
    pub fn new(plan: LivePlan) -> Self {
        Self {
            plan,
            ..Default::default()
        }
    }

    /// Um fato da partida ficou conhecido (ou mudou, como o abate múltiplo): as conquistas ao vivo
    /// que leem ele são refeitas a partir do valor de antes da partida, e avisa a que subiu de
    /// medalha. Refazer do começo deixa o mesmo fato contar uma vez só.
    fn learn(&mut self, fact: &str, value: f64) {
        self.facts.insert(fact.into(), serde_json::json!(value));
        for a in &mut self.plan.achievements {
            if a.rule.fact() != Some(fact) {
                continue;
            }
            let now = a.rule.next(a.base, &self.facts, 0.0);
            let next = medal(&a.steps, now);
            if next > a.medal {
                a.medal = next;
                self.queue.push_back(LiveToast {
                    kind: "achievement",
                    id: a.id.clone(),
                    medal: next,
                    value: now,
                });
            }
        }
    }

    /// A meta vale nesta partida: sem rota, ou a posição bate com ela (sem posição, vale).
    fn applies(&self, metric: Metric, position: &str) -> bool {
        match (
            self.plan.lanes.get(&metric),
            crate::scout::lane_index(position),
        ) {
            (Some(goal), Some(now)) => *goal == now,
            _ => true,
        }
    }

    fn close(&mut self, metric: Metric, time: f64, value: f64, position: &str) {
        if self.closed.contains_key(&metric) || !self.applies(metric, position) {
            return;
        }
        let Some(target) = self.plan.goals.iter().find(|g| g.0 == metric).map(|g| g.1) else {
            return;
        };
        let hit = metric.hit(value, target);
        self.closed.insert(metric, (time, value, hit));
        if hit {
            self.queue.push_back(LiveToast {
                kind: "goal",
                id: metric_id(metric).into(),
                medal: 2,
                value,
            });
        }
    }

    /// Um segundo da partida: a meta para mostrar e o aviso da vez (só em momento calmo).
    pub fn tick(&mut self, i: &LiveInput) -> (Option<LiveGoal>, Option<LiveToast>) {
        let t = i.time;
        let me = i.me;
        if self.start.is_none() {
            self.start = Some(t);
            self.kills = me.kills;
            self.first_blood = i.first_blood;
        }
        let start = self.start.unwrap_or(t);
        // Abates: abate múltiplo e primeiro abate da partida.
        if me.kills > self.kills {
            let new = me.kills - self.kills;
            let chained = self.last_kill.is_some_and(|l| t - l <= MULTI_GAP);
            self.burst = if chained { self.burst + new } else { new };
            self.last_kill = Some(t);
            if i.first_blood && !self.first_blood && self.kills == 0 {
                self.first_blood = true;
                self.learn("firstBlood", 1.0);
            }
            if self.burst >= 2 {
                self.learn("multi", f64::from(self.burst));
            }
        }
        self.first_blood |= i.first_blood;
        self.kills = me.kills;
        // Fechamentos aos 10, 14 e 15 minutos.
        if t >= 600.0 && start < 600.0 && self.cs10.is_none() {
            let cs = f64::from(me.cs);
            self.cs10 = Some(cs);
            self.learn("cs10", cs);
            if self.plan.best_cs10.is_some_and(|b| cs > b) {
                self.queue.push_back(LiveToast {
                    kind: "record",
                    id: "cs10".into(),
                    medal: 3,
                    value: cs,
                });
            }
            self.close(Metric::Cs10, t, cs, &me.position);
            if let Some(foe) = i.foe {
                let d = cs - f64::from(foe.cs);
                self.cs_diff10 = Some(d);
                self.close(Metric::CsDiff10, t, d, &me.position);
            }
        }
        // Sem abates do time não há participação (como no pós-jogo, `Facts::kp14`).
        let team_kills: u32 = i.team.iter().map(|p| p.kills).sum();
        let kp = (team_kills > 0).then(|| f64::from(me.kills + me.assists) / f64::from(team_kills));
        if t >= 840.0 && start < 840.0 && !self.seen14 {
            self.seen14 = true;
            if let Some(kp) = kp {
                self.close(Metric::Kp14, t, kp, &me.position);
            }
        }
        if t >= 900.0 && start < 900.0 && !self.clean15 {
            self.clean15 = true;
            self.learn("deaths15", f64::from(me.deaths));
        }
        if t >= 1500.0 && start < 1500.0 && self.deaths25.is_none() {
            self.deaths25 = Some(me.deaths);
        }
        // A regra da partida: uma vez, no começo, antes de qualquer outro aviso.
        if !self.rule_done && t >= RULE_AT {
            self.rule_done = true;
            if let Some(rule) = self.plan.rule.filter(|_| start < RULE_LATE) {
                self.queue.push_front(LiveToast {
                    kind: "rule",
                    id: rule.into(),
                    medal: 0,
                    value: 0.0,
                });
            }
        }
        self.pocket.step(t, i.gold, me.dead);
        // Momento calmo: morto ou sem perder vida há uns segundos.
        if let Some(h) = i.health {
            if self.health.is_some_and(|old| h < old - 1.0) {
                self.hurt = t;
            }
            self.health = Some(h);
        }
        let calm = me.dead || (i.health.is_some() && t - self.hurt >= CALM);
        // O de ouro sai junto com o ouro (gastou ou morreu).
        let spent = !self.pocket.holding();
        if self.shown.as_ref().is_some_and(|(toast, at)| {
            t - at >= show_time(toast.kind) || (toast.kind == "gold" && spent)
        }) {
            self.shown = None;
        }
        if self.shown.is_none() && calm && self.last_shown.is_none_or(|l| t - l >= GAP_TOAST) {
            // Os acontecimentos primeiro; o ouro no bolso é um estado, visto de novo na hora.
            let next = self.queue.pop_front().or_else(|| {
                self.pocket.ready(t).then(|| {
                    self.pocket.shown(t);
                    LiveToast {
                        kind: "gold",
                        id: "gold".into(),
                        medal: 0,
                        value: i.gold.round(),
                    }
                })
            });
            if let Some(next) = next {
                self.shown = Some((next, t));
                self.last_shown = Some(t);
            }
        }
        (self.goal(i, kp), self.shown.as_ref().map(|s| s.0.clone()))
    }

    /// A meta da vez: a primeira do foco que dá para acompanhar ao vivo e não fechou há mais de
    /// um minuto.
    fn goal(&self, i: &LiveInput, kp: Option<f64>) -> Option<LiveGoal> {
        let t = i.time;
        let minutes = (t / 60.0).max(1.0);
        let me = i.me;
        for &(metric, target) in &self.plan.goals {
            if !self.applies(metric, &me.position) {
                continue;
            }
            let lower_better = metric.lower_better();
            // `pace` = `None`: cedo demais para projetar (nem "à frente" nem "atrás").
            let (value, pace, until) = match metric {
                Metric::Cs10 => {
                    let cs = f64::from(me.cs);
                    (cs, cs10_pace(cs, t, &me.position), Some(600.0))
                }
                Metric::CsDiff10 => {
                    // A diferença entre dois na mesma curva erra para os dois lados (não puxa para
                    // "atrás" como o CS sozinho): a reta desde o zero fica.
                    let Some(foe) = i.foe else { continue };
                    let d = f64::from(me.cs) - f64::from(foe.cs);
                    (d, Some(d * 600.0 / t.max(60.0)), Some(600.0))
                }
                Metric::CsMin => {
                    let v = f64::from(me.cs) / minutes;
                    (v, Some(v), None)
                }
                Metric::VisionMin => {
                    let v = me.ward_score / minutes;
                    (v, Some(v), None)
                }
                Metric::Kp14 => {
                    // Fechada, o valor vem de `closed`; antes disso, sem abates não há o que mostrar.
                    let Some(kp) = kp else { continue };
                    (kp, Some(kp), Some(840.0))
                }
                Metric::DeathsLate => {
                    let Some(at25) = self.deaths25 else { continue };
                    let v = f64::from(me.deaths - at25);
                    (v, Some(v), None)
                }
                _ => continue,
            };
            // Passou do fim sem o app ter visto o momento (aberto depois): não há o que mostrar.
            if until.is_some_and(|u| t >= u) && !self.closed.contains_key(&metric) {
                continue;
            }
            if let Some((closed_at, final_value, hit)) = self.closed.get(&metric).copied() {
                if t - closed_at > CLOSED_SHOWN {
                    continue;
                }
                return Some(LiveGoal {
                    metric,
                    lower_better,
                    target,
                    value: final_value,
                    until,
                    pace: final_value,
                    state: if hit { "hit" } else { "missed" },
                });
            }
            return Some(LiveGoal {
                metric,
                lower_better,
                target,
                value,
                until,
                pace: pace.unwrap_or(value),
                state: match pace {
                    None => "early",
                    Some(p) if metric.hit(p, target) => "ahead",
                    Some(_) => "behind",
                },
            });
        }
        None
    }
}

/// Quanto tempo um aviso fica na tela: o da regra é texto e fica mais.
fn show_time(kind: &str) -> f64 {
    if kind == "rule" { SHOW_RULE } else { SHOW }
}

/// CS aos 10 no ritmo de agora. Ninguém tem CS no primeiro minuto e pouco, e a reta desde o zero
/// dizia "atrás" para quem estava no caminho: a projeção segue a curva medida da rota
/// (`versus::cs_share`). Antes do primeiro ponto medido (`versus::START`) a curva não diz nada e não
/// há projeção (`None`); sem a posição (treino, personalizada), a reta de antes.
fn cs10_pace(cs: f64, t: f64, position: &str) -> Option<f64> {
    let m = t / 60.0;
    let Some(lane) = crate::scout::lane_index(position) else {
        return Some(cs / m.max(1.0) * 10.0);
    };
    if m < crate::versus::START {
        return None;
    }
    Some(cs * crate::versus::cs_share(lane, 10.0) / crate::versus::cs_share(lane, m))
}

/// Nome da medida como na janela ("cs10").
pub fn metric_id(m: Metric) -> &'static str {
    match m {
        Metric::CsMin => "csMin",
        Metric::Cs10 => "cs10",
        Metric::CsDiff10 => "csDiff10",
        Metric::VisionMin => "visionMin",
        Metric::MapControl => "mapControl",
        Metric::EpicShare => "epicShare",
        Metric::Kp14 => "kp14",
        Metric::Kp => "kp",
        Metric::GoldMid => "goldMid",
        Metric::GoldDiff15 => "goldDiff15",
        Metric::DeathsLate => "deathsLate",
        Metric::LaneTakedowns15 => "laneTakedowns15",
        Metric::Caught => "caught",
    }
}

/// Exemplo para o modo de ajuste do overlay.
pub fn preview() -> (LiveGoal, LiveToast) {
    (
        LiveGoal {
            metric: Metric::Cs10,
            lower_better: false,
            target: 62.0,
            value: 58.0,
            until: Some(600.0),
            pace: 64.0,
            state: "ahead",
        },
        LiveToast {
            kind: "achievement",
            id: "cs10".into(),
            medal: 1,
            value: 66.0,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::achievements::tests::fixture;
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
            rule: Some("greedy"),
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
