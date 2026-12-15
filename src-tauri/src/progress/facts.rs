//! Os fatos de uma partida sua no Rift (`Facts`): só números seus e do seu time, guardados no
//! `profile.json` junto da linha dela (`Detail::facts`).

use super::*;
use crate::game::{Game, Objective, RIFT_MAP, Zone, own_side, zone};

/// Distância (unidades do mapa) até o covil para "estava perto" de um monstro épico.
const NEAR_PIT: f64 = 2500.0;
/// Covis do dragão e do barão (o arauto, as larvas e o Atakhan ficam no do barão ou perto).
const PITS: [(f64, f64); 2] = [(9866.0, 4414.0), (5007.0, 10471.0)];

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
        let (x, y) = own_side(team, d.x, d.y);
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
    let at = |minute: i64, f: fn(&crate::game::Spot) -> i64| {
        let (mine, diff) = g.vs_opponent_at(me, minute, f)?;
        Some((mine as f64, diff.map(|d| d as f64)))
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
    let plain = crate::review::plain(g, me, &deaths);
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
        kp: g.kill_share(p),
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
        focus: plain.focus.map(|f| f.rule.to_string()),
        lost_phase: plain.lost_phase,
        missed_fights: Some(missed_n(crate::review::MissedKind::Fight)),
        missed_objectives: Some(missed_n(crate::review::MissedKind::Objective)),
        // A regra depende das partidas mais velhas: quem guarda a linha refaz (`history::settle`).
        rule: None,
        rule_kept: None,
        v: FACTS_V,
    })
}
