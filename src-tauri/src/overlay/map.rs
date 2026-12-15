//! O mapa do Summoner's Rift: inibidores caídos no minimapa e a volta do dragão e do Barão depois
//! de abatidos (o jogo anuncia os dois para todos).

use super::frame::{InhibTimer, ObjectiveTimer};
use crate::hud::Rect;
use crate::live::{self, Game, Team};

/// O inibidor volta 5 min depois de destruído.
pub const INHIB_RESPAWN: f64 = 300.0;
/// O dragão volta 5 min depois de abatido; o Ancião e o Barão, 6 min.
pub const DRAGON_RESPAWN: f64 = 300.0;
pub const ELDER_RESPAWN: f64 = 360.0;
pub const BARON_RESPAWN: f64 = 360.0;
/// Destaque do objetivo no último minuto antes de voltar.
pub const OBJECTIVE_WARN: f64 = 60.0;
/// Lado do Summoner's Rift no minimapa (`mCustomMinimapBackgrounds.mSize` do `map11.bin`).
const MAP_SIZE: f64 = 14850.0;

/// Inibidor do evento → (time, rota: L = topo, C = meio, R = robô). Dois formatos:
/// - o atual, conferido em partidas em 2026-11-27: "Inhib_TChaos_L1_P1_1931666598_0" (time por
///   extenso; rota numerada de baixo para cima: `L0` = robô, `L1` = meio, `L2` = topo; o resto
///   é a posição na rota e um id fixo da estrutura);
/// - o antigo, das referências da comunidade: "Barracks_T1_L1" (T1 = azul, letra da rota).
pub(crate) fn parse_barracks(s: &str) -> Option<(Team, char)> {
    if let Some(rest) = s.strip_prefix("Inhib_T") {
        let mut parts = rest.split('_');
        let team = match parts.next()? {
            "Order" => Team::Order,
            "Chaos" => Team::Chaos,
            _ => return None,
        };
        let lane = match parts.next()? {
            "L0" => 'R',
            "L1" => 'C',
            "L2" => 'L',
            _ => return None,
        };
        return Some((team, lane));
    }
    let rest = s.strip_prefix("Barracks_T")?;
    let mut c = rest.chars();
    let team = match c.next()? {
        '1' => Team::Order,
        '2' => Team::Chaos,
        _ => return None,
    };
    if c.next()? != '_' {
        return None;
    }
    let lane = c.next()?;
    matches!(lane, 'L' | 'C' | 'R').then_some((team, lane))
}

/// Posição dos inibidores no mapa (coordenadas do jogo, as dos eventos de estrutura das partidas).
fn inhib_world(team: Team, lane: char) -> Option<(f64, f64)> {
    Some(match (team, lane) {
        (Team::Order, 'L') => (1171.0, 3571.0),
        (Team::Order, 'C') => (3203.0, 3208.0),
        (Team::Order, 'R') => (3452.0, 1236.0),
        (Team::Chaos, 'L') => (11261.0, 13676.0),
        (Team::Chaos, 'C') => (11598.0, 11667.0),
        (Team::Chaos, 'R') => (13604.0, 11316.0),
        _ => return None,
    })
}

/// Ponto do mapa (x para a direita, y para cima) na tela, dentro do minimapa.
pub fn minimap_point(r: &Rect, (x, y): (f64, f64)) -> (f64, f64) {
    (r.x + x / MAP_SIZE * r.w, r.y + (1.0 - y / MAP_SIZE) * r.h)
}

/// Inibidores caídos e quanto falta para voltarem (o jogo anuncia a queda para todos).
pub fn inhib_timers(game: &Game, my_team: Team, minimap: &Rect) -> Vec<InhibTimer> {
    let mut out: Vec<((Team, char), f64)> = Vec::new();
    for e in &game.events {
        let Some(key) = e.target.as_deref().and_then(parse_barracks) else {
            continue;
        };
        match e.name.as_str() {
            "InhibKilled" => {
                out.retain(|(k, _)| *k != key);
                out.push((key, e.time));
            }
            "InhibRespawned" => out.retain(|(k, t)| *k != key || *t > e.time),
            _ => {}
        }
    }
    out.into_iter()
        .filter_map(|((team, lane), killed)| {
            let seconds = killed + INHIB_RESPAWN - game.time;
            if seconds <= 0.0 {
                return None;
            }
            let (x, y) = minimap_point(minimap, inhib_world(team, lane)?);
            Some(InhibTimer {
                x,
                y,
                seconds,
                ally: team == my_team,
            })
        })
        .collect()
}

/// Volta do dragão e do Barão pelos abates (o jogo anuncia os dois para todos). O primeiro
/// nascimento o jogo já mostra; aqui só a volta depois de um abate.
pub fn objective_timers(game: &Game) -> Vec<ObjectiveTimer> {
    let mut out = Vec::new();
    let mut push = |kind: &str, killed: f64, respawn: f64| {
        let seconds = killed + respawn - game.time;
        if seconds > 0.0 {
            out.push(ObjectiveTimer {
                kind: kind.into(),
                seconds,
                soon: seconds <= OBJECTIVE_WARN,
            });
        }
    };
    let elder = |e: &&live::Event| e.dragon.as_deref() == Some("Elder");
    let dragons: Vec<&live::Event> = game
        .events
        .iter()
        .filter(|e| e.name == "DragonKill")
        .collect();
    if let Some(last) = dragons.last() {
        let elemental = dragons.iter().filter(|e| !elder(e)).count();
        // Alma = 4 dragões de um time. Sem saber quem matou (seriam nomes), com 4 a 6 dragões no
        // total não dá para saber se alguém já tem a alma; com 7, alguém tem.
        let (kind, respawn) = if elder(last) || elemental >= 7 {
            ("elder", ELDER_RESPAWN)
        } else if elemental >= 4 {
            ("dragonOrElder", DRAGON_RESPAWN)
        } else {
            ("dragon", DRAGON_RESPAWN)
        };
        push(kind, last.time, respawn);
    }
    if let Some(last) = game.events.iter().rev().find(|e| e.name == "BaronKill") {
        push("baron", last.time, BARON_RESPAWN);
    }
    out
}
