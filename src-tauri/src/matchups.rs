//! Seu histórico contra cada campeão inimigo da seleção (pedido do usuário em 2026-12-06): das
//! suas partidas do Summoner's Rift guardadas no `profile.json`, as que tiveram aquele campeão como
//! oponente de rota (`Detail::opponent`, que só tem o campeão, nunca o jogador). Vitórias, derrotas
//! e a média das diferenças contra o oponente (CS aos 10, ouro aos 15). Nada sai do PC e nada novo
//! é gravado: só lê o que a análise do fim de partida já guardou.

use crate::profile::Line;
use serde::Serialize;

/// Mapa do Summoner's Rift no histórico do cliente.
const RIFT_MAP: i64 = 11;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    pub champion_id: i64,
    pub games: u32,
    pub wins: u32,
    /// Média de CS aos 10 contra ele (só das partidas com a timeline).
    pub cs_diff10: Option<f64>,
    /// Média de ouro aos 15 contra ele.
    pub gold_diff15: Option<f64>,
    /// Partidas com o mesmo campeão que você está jogando agora (0 se não há campeão).
    pub same_champion: u32,
}

fn mean(v: &[i64]) -> Option<f64> {
    (!v.is_empty()).then(|| v.iter().sum::<i64>() as f64 / v.len() as f64)
}

/// Um registro por inimigo com pelo menos uma partida, na ordem de `enemies`. `mine` = o seu
/// campeão agora (0 = nenhum).
pub fn records(games: &[Line], enemies: &[i64], mine: i64) -> Vec<Record> {
    let mut out: Vec<Record> = Vec::new();
    for &enemy in enemies {
        if enemy <= 0 || out.iter().any(|r| r.champion_id == enemy) {
            continue;
        }
        let lines: Vec<&Line> = games
            .iter()
            .filter(|l| l.map == RIFT_MAP && !l.remake)
            .filter(|l| l.detail.as_ref().is_some_and(|d| d.opponent == enemy))
            .collect();
        if lines.is_empty() {
            continue;
        }
        let pick =
            |f: fn(&Line) -> Option<i64>| lines.iter().filter_map(|l| f(l)).collect::<Vec<_>>();
        out.push(Record {
            champion_id: enemy,
            games: u32::try_from(lines.len()).unwrap_or(u32::MAX),
            wins: u32::try_from(lines.iter().filter(|l| l.win).count()).unwrap_or(0),
            cs_diff10: mean(&pick(|l| l.detail.as_ref()?.cs_diff10)),
            gold_diff15: mean(&pick(|l| l.detail.as_ref()?.gold_diff15)),
            same_champion: u32::try_from(
                lines
                    .iter()
                    .filter(|l| mine > 0 && l.champion == mine)
                    .count(),
            )
            .unwrap_or(0),
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::Detail;

    fn line(champion: i64, opponent: i64, win: bool, cs: Option<i64>, map: i64) -> Line {
        Line {
            map,
            win,
            champion,
            detail: Some(Detail {
                opponent,
                cs_diff10: cs,
                gold_diff15: cs.map(|c| c * 30),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    #[test]
    fn counts_only_rift_games_against_that_lane_opponent() {
        let games = vec![
            line(1, 122, true, Some(10), 11),
            line(2, 122, false, Some(-20), 11),
            line(1, 122, false, None, 11),
            // ARAM e partida refeita não contam.
            line(1, 122, true, Some(5), 12),
            Line {
                remake: true,
                ..line(1, 122, true, Some(5), 11)
            },
            line(1, 86, true, Some(3), 11),
            // Sem detalhe: não se sabe o oponente.
            Line {
                map: 11,
                ..Default::default()
            },
        ];
        let r = records(&games, &[122, 7, 86, 122], 1);
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].champion_id, 122);
        assert_eq!((r[0].games, r[0].wins, r[0].same_champion), (3, 1, 2));
        assert_eq!(r[0].cs_diff10, Some(-5.0));
        assert_eq!(r[0].gold_diff15, Some(-150.0));
        assert_eq!((r[1].champion_id, r[1].games), (86, 1));
        // Sem campeão seu ainda: nenhuma "com o mesmo".
        assert_eq!(records(&games, &[122], 0)[0].same_champion, 0);
        assert!(records(&games, &[0, -1], 1).is_empty());
    }
}
