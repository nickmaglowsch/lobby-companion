//! A partida ao longo do tempo: o gráfico (`points`), as viradas, onde ela foi perdida, o que
//! aconteceu sem você e o que rever no replay.

use super::*;

// ----- Onde a partida foi perdida, o que aconteceu sem você e o que rever no replay (fase 3 do
// plano de análises, pedido do usuário em 2026-12-10, de pesquisa com coaches). **Não calibrados**
// (2026-12-10): pontos de partida pela regra do jogo; recalibrar com as partidas reais. -----

/// Fim do meio de jogo (ms): as rotas vão até `LANING` (14 min), o meio até aqui, o fim depois.
const MID_END: i64 = 25 * 60_000;
/// Objetivo épico do inimigo "sem você": você vivo a mais que isto (unidades do mapa) dele.
const MISSED_FAR: f64 = 5000.0;
/// Monstros do mesmo tipo pegos até este tempo (ms) um do outro são o mesmo objetivo: o cliente manda
/// uma morte por larva do Vazio, e um ninho virava 3 "objetivos sem você" (na partida do usuário de
/// 2026-12-10, 3 dos 6).
const SAME_OBJECTIVE: i64 = 60_000;
/// Luta "sem você": você vivo, fora dela e a mais que isto do centro dela.
const MISSED_FIGHT: f64 = 3000.0;
/// Uma luta: pelo menos tantas mortes (de qualquer time), cada uma a até `FIGHT_TIME` e
/// `FIGHT_NEAR` de outra da mesma luta.
const FIGHT_MIN: usize = 3;
/// A luta que mais custou só entra no roteiro se tirou pelo menos isto da chance de vitória
/// (a chance logo antes da primeira morte contra a de `FIGHT_TIME` depois da última).
const FIGHT_COST: f64 = 0.03;
/// Dois momentos do roteiro a menos que isto (ms) um do outro são o mesmo: fica o primeiro da lista.
const REPLAY_SAME: i64 = 30_000;
/// "Boa para rever": a chance de vitória do seu time entre `CLOSE_LOW` e `CLOSE_HIGH` em pelo
/// menos `CLOSE_SHARE` dos pontos (a partida ficou em aberto, decidida por detalhes).
const CLOSE_LOW: f64 = 0.35;
const CLOSE_HIGH: f64 = 0.65;
const CLOSE_SHARE: f64 = 0.6;

/// Fase da partida: rotas (0–14 min), meio (14–25) e fim (25+).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GamePhase {
    Early,
    Mid,
    Late,
}

impl GamePhase {
    /// Na ordem do tempo (é a do desempate).
    pub const ALL: [Self; 3] = [Self::Early, Self::Mid, Self::Late];

    /// Começo e fim (ms).
    fn span(self) -> (i64, i64) {
        match self {
            Self::Early => (0, LANING),
            Self::Mid => (LANING, MID_END),
            Self::Late => (MID_END, i64::MAX),
        }
    }
}

/// Em derrota: a fase em que o ouro do time mais caiu e quanto (negativo; sem queda em nenhuma, a
/// variação da fase em que a chance de vitória mais caiu, que é ≥ 0).
#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LostPhase {
    pub phase: GamePhase,
    pub gold: i64,
}

/// Onde a partida foi perdida (só em derrota, `win` = falso): por fase, quanto o ouro do time
/// (`Point::team_gold`, do seu lado) mudou do começo ao fim dela (o ponto mais novo até cada
/// limite); a de maior queda. Sem queda em nenhuma (perdeu à frente no ouro), a fase em que a
/// chance de vitória mais caiu; sem isso também, nada. Empate: a fase mais cedo.
pub(crate) fn lost_phase(points: &[Point], win: bool) -> Option<LostPhase> {
    if win {
        return None;
    }
    let end = points.last()?.t;
    let at = |t: i64| points.iter().rev().find(|p| p.t <= t);
    let phases: Vec<(GamePhase, i64, Option<f64>)> = GamePhase::ALL
        .into_iter()
        .filter_map(|phase| {
            let (from, to) = phase.span();
            if end <= from {
                return None;
            }
            let (a, b) = (at(from)?, at(to.min(end))?);
            let win = b.win.zip(a.win).map(|(b, a)| b - a);
            Some((phase, b.team_gold - a.team_gold, win))
        })
        .collect();
    let by_gold = phases
        .iter()
        .filter(|p| p.1 < 0)
        .min_by_key(|p| p.1)
        .map(|p| (p.0, p.1));
    let by_chance = || {
        phases
            .iter()
            .filter_map(|p| Some((p.0, p.1, p.2.filter(|d| *d < 0.0)?)))
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|p| (p.0, p.1))
    };
    by_gold
        .or_else(by_chance)
        .map(|(phase, gold)| LostPhase { phase, gold })
}

/// O que aconteceu sem você: um objetivo épico que o inimigo pegou ou uma luta do seu time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MissedKind {
    Objective,
    Fight,
}

/// Algo que aconteceu sem você (`missed`): no `t` (ms) do objetivo ou da primeira morte da luta,
/// com você morto (`dead`, `distance` = 0) ou longe (`distance` em unidades do mapa).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Missed {
    pub t: i64,
    pub kind: MissedKind,
    pub objective: Option<Objective>,
    pub dead: bool,
    pub distance: i64,
}

/// As lutas da partida: grupos de mortes (de qualquer time; `g.kills` em ordem de tempo), cada uma a
/// até `FIGHT_TIME` e `FIGHT_NEAR` de outra do mesmo grupo, com pelo menos `FIGHT_MIN`. Índices em
/// `g.kills`, na ordem do tempo.
pub(crate) fn fights(g: &Game) -> Vec<Vec<usize>> {
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for (i, k) in g.kills.iter().enumerate() {
        let close = |j: &usize| {
            let o = &g.kills[*j];
            (k.t - o.t).abs() <= FIGHT_TIME && (k.x - o.x).hypot(k.y - o.y) <= FIGHT_NEAR
        };
        match groups.iter_mut().find(|c| c.iter().any(close)) {
            Some(c) => c.push(i),
            None => groups.push(vec![i]),
        }
    }
    groups.retain(|c| c.len() >= FIGHT_MIN);
    groups
}

/// Você estava morto em `t` (ms): entre uma morte sua e o renascer (tempo morto do nível dela).
pub(super) fn dead_at(g: &Game, me: usize, t: i64) -> bool {
    g.kills
        .iter()
        .filter(|k| k.victim == me)
        .any(|k| (k.t..respawn_at(k.t, g.level_before(me, k.t))).contains(&t))
}

/// Objetivos épicos que o inimigo pegou e lutas do seu time sem você, em ordem de tempo:
/// - objetivo: você morto (`dead_at`) ou vivo a mais de `MISSED_FAR` dele (posição estimada pelos
///   quadros, `Game::position`; objetivo sem posição só conta com você morto);
/// - luta (`fights`): com alguém do seu time, sem você entre quem matou, morreu ou ajudou, você vivo
///   na primeira morte e a mais de `MISSED_FIGHT` do centro dela (a média das mortes).
pub(crate) fn missed(g: &Game, me: usize) -> Vec<Missed> {
    missed_in(g, me, &fights(g))
}

/// `missed` com as lutas da partida já achadas (`fights`).
pub(super) fn missed_in(g: &Game, me: usize, fights: &[Vec<usize>]) -> Vec<Missed> {
    let team = g.players[me].team;
    let mut out = Vec::new();
    // Um ninho de larvas vem como uma morte por larva: conta uma vez (a primeira), como os outros.
    let mut last: Option<(Objective, i64)> = None;
    for o in g
        .objectives
        .iter()
        .filter(|o| o.kind.epic() && o.team != team)
    {
        let same_nest = last.is_some_and(|(k, t)| k == o.kind && o.t - t <= SAME_OBJECTIVE);
        last = Some((o.kind, o.t));
        if same_nest {
            continue;
        }
        let dead = dead_at(g, me, o.t);
        let placed = o.x != 0.0 || o.y != 0.0;
        let distance = if dead {
            0.0
        } else if let Some((x, y)) = g.position(me, o.t).filter(|_| placed) {
            (x - o.x).hypot(y - o.y)
        } else {
            continue;
        };
        if dead || distance > MISSED_FAR {
            out.push(Missed {
                t: o.t,
                kind: MissedKind::Objective,
                objective: Some(o.kind),
                dead,
                distance: distance.round() as i64,
            });
        }
    }
    for c in fights {
        let kills: Vec<&Kill> = c.iter().map(|i| &g.kills[*i]).collect();
        let with_me = kills
            .iter()
            .any(|k| k.victim == me || k.killer == Some(me) || k.assists.contains(&me));
        let ours = kills
            .iter()
            .any(|k| ally(g, me, k.victim) || k.killer.is_some_and(|i| ally(g, me, i)));
        let t = kills[0].t;
        if with_me || !ours || dead_at(g, me, t) {
            continue;
        }
        let n = kills.len() as f64;
        let (cx, cy) = (
            kills.iter().map(|k| k.x).sum::<f64>() / n,
            kills.iter().map(|k| k.y).sum::<f64>() / n,
        );
        let Some((x, y)) = g.position(me, t) else {
            continue;
        };
        let distance = (x - cx).hypot(y - cy);
        if distance > MISSED_FIGHT {
            out.push(Missed {
                t,
                kind: MissedKind::Fight,
                objective: None,
                dead: false,
                distance: distance.round() as i64,
            });
        }
    }
    out.sort_by_key(|m| m.t);
    out
}

/// Um momento para rever no replay do cliente.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MomentKind {
    FirstDeath,
    FirstObjectiveLost,
    CostliestFight,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Moment {
    pub t: i64,
    pub kind: MomentKind,
}

/// O roteiro de revisão a partir dos candidatos, na ordem de prioridade: sem repetir o mesmo
/// momento (a menos de `REPLAY_SAME` de um que já entrou, fica o primeiro da lista); em ordem de tempo.
pub(super) fn moments_to_watch(candidates: &[(Option<i64>, MomentKind)]) -> Vec<Moment> {
    let mut out: Vec<Moment> = Vec::new();
    for (t, kind) in candidates {
        if let Some(t) = *t
            && out.iter().all(|m| (m.t - t).abs() >= REPLAY_SAME)
        {
            out.push(Moment { t, kind: *kind });
        }
    }
    out.sort_by_key(|m| m.t);
    out
}

/// Até 3 momentos para rever no replay: a sua primeira morte, o primeiro objetivo épico que o
/// inimigo pegou e a luta (`fights`, com ou sem você) que mais tirou da chance de vitória do seu
/// time (`winprob::at` logo antes da primeira morte e `FIGHT_TIME` depois da última; só a partir de
/// `FIGHT_COST`).
#[cfg(test)]
pub(super) fn replay(g: &Game, me: usize) -> Vec<Moment> {
    replay_in(g, me, &fights(g))
}

/// `replay` com as lutas da partida já achadas (`fights`).
pub(super) fn replay_in(g: &Game, me: usize, fights: &[Vec<usize>]) -> Vec<Moment> {
    let team = g.players[me].team;
    let end = g.end_ms();
    let first_death = g.kills.iter().find(|k| k.victim == me).map(|k| k.t);
    let first_lost = g
        .objectives
        .iter()
        .filter(|o| o.kind.epic() && o.team != team)
        .map(|o| o.t)
        .min();
    let costliest = fights
        .iter()
        .filter_map(|c| {
            let from = g.kills[c[0]].t;
            let to = c.iter().map(|i| g.kills[*i].t).max()?;
            let after = (to + FIGHT_TIME).min(end).max(to);
            let drop = winprob::at(g, team, after) - winprob::at(g, team, from - 1);
            (drop <= -FIGHT_COST).then_some((from, drop))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(t, _)| t);
    moments_to_watch(&[
        (first_death, MomentKind::FirstDeath),
        (first_lost, MomentKind::FirstObjectiveLost),
        (costliest, MomentKind::CostliestFight),
    ])
}

/// "Boa para rever": a chance de vitória ficou entre `CLOSE_LOW` e `CLOSE_HIGH` em pelo menos
/// `CLOSE_SHARE` dos pontos com a chance (fora do Rift, nunca).
pub(crate) fn close(points: &[Point]) -> bool {
    let chances: Vec<f64> = points.iter().filter_map(|p| p.win).collect();
    let near = chances
        .iter()
        .filter(|w| (CLOSE_LOW..=CLOSE_HIGH).contains(*w))
        .count();
    !chances.is_empty() && near as f64 >= CLOSE_SHARE * chances.len() as f64
}

/// As maiores variações da chance de vitória, sem sobreposição, em ordem de tempo.
pub(super) fn swings(g: &Game, me: usize) -> Vec<Swing> {
    const STEP: i64 = 10_000;
    let team = g.players[me].team;
    let end = g.end_ms();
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

pub(super) fn points(g: &Game, me: usize, reference: Option<&Reference>) -> Vec<Point> {
    let team = g.players[me].team;
    let side = if team == 100 { 1 } else { -1 };
    let foe = g.opponent(me);
    let end = g.minutes();
    let averages = reference.filter(|_| g.map == RIFT_MAP).map(|r| &r.averages);
    let reference_cs = |t: i64| {
        let a = averages?;
        let m = t as f64 / 60_000.0;
        match g.players[me].lane {
            Some(lane) => Some(versus::cs_along(a.expected(Stat::Cs, end)?, lane, end, m)),
            None => a.expected(Stat::Cs, m),
        }
    };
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
            reference_cs: reference_cs(f.t),
        })
        .collect()
}
