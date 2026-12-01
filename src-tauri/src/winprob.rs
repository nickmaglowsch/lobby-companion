//! Chance de vitória ao longo da partida (Summoner's Rift): regressão logística sobre a diferença de
//! ouro, XP, CS, abates, torres, inibidores e objetivos, com a interação com o tempo.
//!
//! Pesos do `lol winprob train` do lol-review (do mesmo autor), treinado em 2026-11-30 com 15.130
//! ranqueadas do BR1; validação cruzada: log loss 0,546, acerto 70,5%, bem calibrado em todas as
//! faixas. Só números: nenhuma partida vem no app. É uma estimativa média do elo da base: não sabe
//! de composição, itens nem de quem está jogando. Só para depois da partida.

use crate::game::{Game, Objective};

const BIAS: f64 = -0.01134;
const MINUTE: f64 = 0.068782;
const GOLD: f64 = 0.48612;
const GOLD_M: f64 = -0.315122;
const XP: f64 = 0.121635;
const XP_M: f64 = -0.037181;
const CS: f64 = -0.002253;
const KILLS: f64 = -0.097411;
const TOWERS: f64 = -0.143029;
const TOWERS_M: f64 = 0.132314;
const INHIBS: f64 = 0.03542;
const INHIBS_DOWN: f64 = 0.275774;
const DRAGONS: f64 = 0.247856;
const SOUL: f64 = 0.157441;
const ELDER_ACTIVE: f64 = 0.409953;
const BARON_ACTIVE: f64 = 0.213026;
const BARONS: f64 = -0.166144;
const HERALDS: f64 = 0.058815;
const GRUBS: f64 = 0.015051;
const ATAKHAN: f64 = 0.198703;

const BARON_BUFF: i64 = 180_000;
const ELDER_BUFF: i64 = 150_000;
const INHIB_RESPAWN: i64 = 300_000;

/// Chance de vitória do time azul (100) em `t` (ms), com ouro, XP e CS interpolados entre os quadros.
fn blue(game: &Game, t: i64) -> f64 {
    let (gold, xp, cs) = game.team_diff(t);
    let m = t as f64 / 60_000.0 / 30.0;
    let side = |team: i64| if team == 100 { 1.0 } else { -1.0 };
    let kills: f64 = game
        .kills
        .iter()
        .filter(|k| k.t <= t)
        .map(|k| -side(game.players[k.victim].team))
        .sum();
    let sum = |kind: Objective, since: i64| -> f64 {
        game.objectives
            .iter()
            .filter(|o| o.kind == kind && o.t <= t && t - o.t <= since)
            .map(|o| side(o.team))
            .sum()
    };
    let all = i64::MAX;
    // Alma: o primeiro time a chegar a 4 dragões elementais.
    let (mut blue, mut red, mut soul) = (0, 0, 0.0);
    for o in &game.objectives {
        if o.kind == Objective::Dragon && o.t <= t {
            let n = if o.team == 100 { &mut blue } else { &mut red };
            *n += 1;
            if *n == 4 && soul == 0.0 {
                soul = side(o.team);
            }
        }
    }
    // Um buff por time, não um por abate: em dois barões seguidos o segundo só renova.
    let active = |kind: Objective, since: i64| sum(kind, since).clamp(-1.0, 1.0);
    let towers = sum(Objective::Tower, all);
    let z = BIAS
        + MINUTE * m
        + (GOLD + GOLD_M * m) * gold / 1000.0
        + (XP + XP_M * m) * xp / 1000.0
        + CS * cs / 10.0
        + KILLS * kills / 5.0
        + (TOWERS + TOWERS_M * m) * towers
        + INHIBS * sum(Objective::Inhibitor, all)
        + INHIBS_DOWN * sum(Objective::Inhibitor, INHIB_RESPAWN)
        + DRAGONS * sum(Objective::Dragon, all)
        + SOUL * soul
        + ELDER_ACTIVE * active(Objective::Elder, ELDER_BUFF)
        + BARON_ACTIVE * active(Objective::Baron, BARON_BUFF)
        + BARONS * sum(Objective::Baron, all)
        + HERALDS * sum(Objective::Herald, all)
        + GRUBS * sum(Objective::Grubs, all)
        + ATAKHAN * sum(Objective::Atakhan, all);
    1.0 / (1.0 + (-z).exp())
}

/// Chance de vitória do `team` em `t` (ms).
pub fn at(game: &Game, team: i64, t: i64) -> f64 {
    let p = blue(game, t);
    if team == 100 { p } else { 1.0 - p }
}
