//! Relógio do mapa no Summoner's Rift: ondas de tropas com canhão e o nascimento das Vastilarvas
//! e do Arauto. Tudo sai do relógio do jogo (`gameTime`) e do evento `MinionsSpawning` da API da
//! partida; são regras fixas do mapa, iguais para os dois times (nada que o jogo esconda).
//!
//! Regras do patch 26.1 (janeiro de 2026), pelas notas do patch e guias da comunidade (a wiki e o
//! site da Riot não abrem daqui); **não conferidas numa partida**:
//! - primeira onda aos 0:30 (antes 1:05); depois uma a cada 30 s, a cada 25 s a partir dos 14:00 e
//!   a cada 20 s a partir dos 30:00;
//! - tropa de cerco (canhão) a cada 3 ondas até os 14:00 (a primeira é a 3ª onda, antes a 4ª), a
//!   cada 2 até os 25:00 e em toda onda depois;
//! - Vastilarvas aos 8:00 (uma vez só, desde o 25.09) e Arauto aos 15:00 (uma vez só).
//!
//! Se o jogo mandar o `MinionsSpawning`, a primeira onda vem dele (o horário pode mudar num patch).
//! Mudou uma regra: trocar as constantes e o teste.

use crate::live::Game;

/// Primeira onda quando a API não mandou o `MinionsSpawning`.
pub const FIRST_WAVE: f64 = 30.0;
/// Trocas do intervalo entre as ondas: (a partir de, intervalo).
const INTERVALS: [(f64, f64); 3] = [(0.0, 30.0), (840.0, 25.0), (1800.0, 20.0)];
/// Ondas entre um canhão e outro: (a partir de, a cada quantas ondas).
const CANNON_EVERY: [(f64, u32); 3] = [(0.0, 3), (840.0, 2), (1500.0, 1)];
/// Nascimento das Vastilarvas e do Arauto.
pub const GRUBS_SPAWN: f64 = 480.0;
pub const HERALD_SPAWN: f64 = 900.0;
/// O nascimento aparece este tanto antes (antes disso, não ajuda a decidir nada).
pub const SPAWN_LEAD: f64 = 120.0;

/// Valor da tabela que vale no tempo `t` (a última entrada que já começou).
fn at<T: Copy>(table: &[(f64, T)], t: f64) -> T {
    table
        .iter()
        .rev()
        .find(|(from, _)| t >= *from)
        .map_or(table[0].1, |(_, v)| *v)
}

/// Próxima onda com canhão depois de `now`: (segundos até ela nascer, quantas ondas faltam; 1 = a
/// próxima). `first` = nascimento da primeira onda.
pub fn next_cannon(now: f64, first: f64) -> Option<(f64, u32)> {
    if !now.is_finite() || !first.is_finite() {
        return None;
    }
    let (mut spawn, mut since, mut ahead) = (first, 0u32, 0u32);
    // Uma partida longa tem umas 150 ondas: o limite só protege de um relógio absurdo.
    for _ in 0..2000 {
        since += 1;
        let cannon = since >= at(&CANNON_EVERY, spawn);
        if cannon {
            since = 0;
        }
        if spawn > now {
            ahead += 1;
            if cannon {
                return Some((spawn - now, ahead));
            }
        }
        spawn += at(&INTERVALS, spawn);
    }
    None
}

/// Nascimento da primeira onda: o do evento `MinionsSpawning`, senão o da regra.
pub fn first_wave(game: &Game) -> f64 {
    game.events
        .iter()
        .find(|e| e.name == "MinionsSpawning")
        .map_or(FIRST_WAVE, |e| e.time)
}

/// Quanto falta para as Vastilarvas e o Arauto nascerem, só nos `SPAWN_LEAD` segundos antes.
pub fn spawns(now: f64) -> Vec<(&'static str, f64)> {
    [("grubs", GRUBS_SPAWN), ("herald", HERALD_SPAWN)]
        .into_iter()
        .filter_map(|(kind, at)| {
            let left = at - now;
            (left > 0.0 && left <= SPAWN_LEAD).then_some((kind, left))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As ondas com canhão nos primeiros minutos: 3ª, 6ª, 9ª… (0:30 + 30 s por onda).
    #[test]
    fn cannon_every_third_wave_early() {
        // Antes da primeira onda: o canhão é a 3ª (1:30), a três ondas.
        assert_eq!(next_cannon(0.0, 30.0), Some((90.0, 3)));
        // 1:00 já passou (2ª onda nasceu): canhão às 1:30, a próxima onda.
        assert_eq!(next_cannon(60.0, 30.0), Some((30.0, 1)));
        // Logo depois do canhão: o próximo é a 6ª onda (3:00).
        assert_eq!(next_cannon(91.0, 30.0), Some((89.0, 3)));
        // Na hora exata do nascimento a onda já saiu.
        assert_eq!(next_cannon(90.0, 30.0), Some((90.0, 3)));
        // Primeira onda em outro horário (o evento manda): tudo anda junto.
        assert_eq!(next_cannon(0.0, 65.0), Some((125.0, 3)));
    }

    #[test]
    fn cannon_cadence_speeds_up_after_14_and_25() {
        // Ondas a cada 30 s até 14:00: a 28ª nasce aos 14:00 (30 + 27 × 30 = 840).
        // Canhão na 27ª (13:30); a partir dos 14:00, a cada 2 ondas de 25 s: a 28ª (14:00) não
        // tem, a 29ª (14:25) tem.
        assert_eq!(next_cannon(811.0, 30.0), Some((54.0, 2)));
        // Depois dos 25:00, toda onda tem canhão.
        let (left, ahead) = next_cannon(1600.0, 30.0).unwrap();
        assert_eq!(ahead, 1);
        assert!(left <= 25.0);
        // Depois dos 30:00, a cada 20 s.
        let (left, _) = next_cannon(1900.0, 30.0).unwrap();
        assert!(left <= 20.0);
        assert_eq!(next_cannon(f64::NAN, 30.0), None);
    }

    #[test]
    fn grubs_and_herald_only_shortly_before_they_spawn() {
        assert!(spawns(0.0).is_empty());
        assert_eq!(spawns(400.0), vec![("grubs", 80.0)]);
        assert!(spawns(480.0).is_empty());
        assert_eq!(spawns(850.0), vec![("herald", 50.0)]);
        assert!(spawns(1000.0).is_empty());
    }
}
