//! Plano de jogo da composição, na seleção (pedido do usuário em 2026-12-06): em que fase da partida
//! cada time costuma ser mais forte. Para cada campeão, o WR do lolalytics por duração da partida
//! (`sidebar.time` do `build-full`, a mesma resposta do build; cache de 6 h) menos o WR dele em
//! todas as durações; o time é a média dos seus campeões. Mais a linha de frente (campeões com a
//! classe "tank" no cliente). É tendência estatística de partidas de outros, não previsão desta.
//!
//! `sidebar.time.time` = partidas por faixa de duração (1 = menos de 15 min, 2 = 15–20, …, 7 = 40
//! ou mais; conferido em 2026-12-01). `sidebar.time.timeWin` vem na mesma resposta, mas o formato
//! (vitórias ou WR em %) **não foi conferido**: o parser aceita os dois e só usa o que fecha com o
//! WR do cabeçalho (`header.wr`); se nenhum fechar, o campeão fica de fora.

use crate::assets::Assets;
use crate::metric::shrink_factor;
use crate::mode::Mode;
use serde::Serialize;
use serde_json::Value;

/// Faixas de duração de cada fase: cedo (até 20 min), meio (20–30) e fim (30 ou mais).
const PHASES: [&[usize]; 3] = [&[1, 2], &[3, 4], &[5, 6, 7]];
pub const PHASE_NAMES: [&str; 3] = ["early", "mid", "late"];
/// Partidas mínimas do campeão e de cada fase.
const MIN_GAMES: f64 = 300.0;
const MIN_PHASE: f64 = 100.0;
/// O WR das faixas tem que bater com o do cabeçalho até aqui (pontos).
const TOLERANCE: f64 = 2.0;
/// Diferença entre os times (pontos de WR) a partir da qual uma fase é "do seu time".
pub const EDGE: f64 = 1.0;
/// Campeões com dado em **cada** time para dar o conselho; abaixo disso, só os números (preliminar).
pub const MIN_TEAM: usize = 3;

/// WR do campeão em cada fase menos o WR dele em geral (pontos), encolhido pela amostra da fase
/// (`metric::shrink_factor`, o mesmo de bans e picks); `None` = pouca amostra.
pub type Phases = [Option<f64>; 3];

/// Lê as fases do `build-full`. `None` = sem dado ou num formato que não fecha com o cabeçalho.
pub fn phases(v: &Value) -> Option<Phases> {
    let time = v.pointer("/sidebar/time/time")?.as_object()?;
    let win = v.pointer("/sidebar/time/timeWin")?.as_object()?;
    let header = v.pointer("/header/wr")?.as_f64()?;
    let get = |o: &serde_json::Map<String, Value>, k: usize| {
        o.get(&k.to_string()).and_then(Value::as_f64).unwrap_or(0.0)
    };
    let n: Vec<f64> = (1..=7).map(|k| get(time, k)).collect();
    let w: Vec<f64> = (1..=7).map(|k| get(win, k)).collect();
    let total: f64 = n.iter().sum();
    if total < MIN_GAMES || n.iter().chain(&w).any(|x| !x.is_finite() || *x < 0.0) {
        return None;
    }
    let overall = |wr: &[f64]| wr.iter().zip(&n).map(|(r, n)| r * n).sum::<f64>() / total;
    // Vitórias por faixa…
    let as_wins: Vec<f64> = w
        .iter()
        .zip(&n)
        .map(|(w, n)| if *n > 0.0 { w / n * 100.0 } else { 0.0 })
        .collect();
    let wins_ok =
        w.iter().zip(&n).all(|(w, n)| w <= n) && (overall(&as_wins) - header).abs() <= TOLERANCE;
    // …ou WR em % por faixa.
    let pct_ok = w.iter().all(|x| *x <= 100.0) && (overall(&w) - header).abs() <= TOLERANCE;
    let wr = match (wins_ok, pct_ok) {
        (true, _) => as_wins,
        (false, true) => w,
        _ => return None,
    };
    let base = overall(&wr);
    Some(PHASES.map(|ks| {
        let games: f64 = ks.iter().map(|k| n[k - 1]).sum();
        // Fase com poucas partidas fica perto de zero (o mesmo encolhimento do resto do draft).
        (games >= MIN_PHASE).then(|| {
            (ks.iter().map(|k| wr[k - 1] * n[k - 1]).sum::<f64>() / games - base)
                * shrink_factor(games as u64)
        })
    }))
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GamePlan {
    /// Média do seu time e do inimigo em cada fase (pontos de WR contra o geral de cada campeão).
    pub allies: Phases,
    pub enemies: Phases,
    /// Campeões que entraram na conta de cada time.
    pub ally_count: u32,
    pub enemy_count: u32,
    /// Fase em que o seu time leva mais vantagem (ou menos desvantagem), se passa de `EDGE`; e a
    /// fase em que mais perde.
    pub best: Option<String>,
    pub worst: Option<String>,
    /// Menos de `MIN_TEAM` campeões com dado em algum time: sem conselho, só os números.
    pub preliminary: bool,
    /// Campeões com a classe "tank" no cliente, em cada time.
    pub ally_tanks: u32,
    pub enemy_tanks: u32,
}

/// Média de cada fase entre os campeões com dado.
fn team(list: &[Phases]) -> Phases {
    std::array::from_fn(|i| {
        let v: Vec<f64> = list.iter().filter_map(|p| p[i]).collect();
        (!v.is_empty()).then(|| v.iter().sum::<f64>() / v.len() as f64)
    })
}

fn tanks(ids: &[i64], assets: Option<&Assets>) -> u32 {
    let Some(a) = assets else { return 0 };
    let n = ids
        .iter()
        .filter(|id| {
            a.champion(**id)
                .is_some_and(|c| c.roles.iter().any(|r| r == "tank"))
        })
        .count();
    u32::try_from(n).unwrap_or(0)
}

/// Junta os campeões dos dois times (`None` = sem dado do campeão).
pub fn plan(
    allies: &[(i64, Option<Phases>)],
    enemies: &[(i64, Option<Phases>)],
    assets: Option<&Assets>,
) -> GamePlan {
    let known = |v: &[(i64, Option<Phases>)]| v.iter().filter_map(|(_, p)| *p).collect::<Vec<_>>();
    let (a, e) = (known(allies), known(enemies));
    let (ta, te) = (team(&a), team(&e));
    // Com poucos campeões, a média de um time é ruído: nada de conselho.
    let preliminary = a.len() < MIN_TEAM || e.len() < MIN_TEAM;
    let diffs: Vec<(usize, f64)> = if preliminary {
        Vec::new()
    } else {
        (0..3).filter_map(|i| Some((i, ta[i]? - te[i]?))).collect()
    };
    let best = diffs
        .iter()
        .max_by(|x, y| x.1.total_cmp(&y.1))
        .filter(|(_, d)| *d >= EDGE)
        .map(|(i, _)| PHASE_NAMES[*i].to_string());
    let worst = diffs
        .iter()
        .min_by(|x, y| x.1.total_cmp(&y.1))
        .filter(|(_, d)| *d <= -EDGE)
        .map(|(i, _)| PHASE_NAMES[*i].to_string());
    let ids = |v: &[(i64, Option<Phases>)]| v.iter().map(|(id, _)| *id).collect::<Vec<_>>();
    GamePlan {
        allies: ta,
        enemies: te,
        ally_count: u32::try_from(a.len()).unwrap_or(0),
        enemy_count: u32::try_from(e.len()).unwrap_or(0),
        best,
        worst,
        preliminary,
        ally_tanks: tanks(&ids(allies), assets),
        enemy_tanks: tanks(&ids(enemies), assets),
    }
}

/// Plano e histórico no confronto só existem na seleção do Rift, com a opção ligada (nem ARAM, nem
/// Desordem, nem Arena).
pub fn allowed(on: bool, in_champ_select: bool, mode: Mode) -> bool {
    on && in_champ_select && mode == Mode::Rift
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Números inventados, com o formato da resposta.
    fn build(wr: f64, time: Value, win: Value) -> Value {
        json!({"header": {"wr": wr}, "sidebar": {"time": {"time": time, "timeWin": win}}})
    }

    #[test]
    fn only_in_the_rift_champ_select_with_the_option_on() {
        assert!(allowed(true, true, Mode::Rift));
        assert!(!allowed(false, true, Mode::Rift));
        assert!(!allowed(true, false, Mode::Rift));
        for mode in [Mode::Aram, Mode::Mayhem, Mode::Other] {
            assert!(!allowed(true, true, mode), "{mode:?}");
        }
    }

    #[test]
    fn reads_wins_or_percent_and_checks_against_the_header() {
        let time = json!({"1": 100, "2": 300, "3": 400, "4": 300, "5": 200, "6": 100, "7": 50});
        // Vitórias: cedo 220/400 = 55%, meio 350/700 = 50%, fim 150/350 ≈ 42,9%; geral 720/1450.
        let wins = json!({"1": 55, "2": 165, "3": 200, "4": 150, "5": 90, "6": 40, "7": 20});
        // A diferença de cada fase vem encolhida pela amostra dela: n/(n + 300).
        let overall = 720.0 / 1450.0 * 100.0;
        let p = phases(&build(overall, time.clone(), wins)).unwrap();
        assert!((p[0].unwrap() - (55.0 - overall) * 400.0 / 700.0).abs() < 1e-9);
        assert!((p[1].unwrap() - (50.0 - overall) * 700.0 / 1000.0).abs() < 1e-9);
        assert!(p[2].unwrap() < 0.0);
        // Em %: o mesmo resultado.
        let pct = json!({"1": 55, "2": 55, "3": 50, "4": 50, "5": 45, "6": 40, "7": 40});
        let p2 = phases(&build(overall, time.clone(), pct)).unwrap();
        assert!((p2[0].unwrap() - (55.0 - overall) * 400.0 / 700.0).abs() < 1e-9);
        // Não fecha com o cabeçalho: fora.
        assert_eq!(phases(&build(60.0, time.clone(), json!({"1": 55}))), None);
        // Sem as faixas, ou com pouca amostra: fora.
        assert_eq!(phases(&json!({"header": {"wr": 50.0}})), None);
        assert_eq!(
            phases(&build(50.0, json!({"1": 10}), json!({"1": 5}))),
            None
        );
        // Fase com pouca amostra fica sem valor.
        let few_late = json!({"1": 200, "2": 300, "3": 400, "4": 300, "5": 50});
        let w = json!({"1": 100, "2": 150, "3": 200, "4": 150, "5": 25});
        assert_eq!(phases(&build(50.0, few_late, w)).unwrap()[2], None);
    }

    #[test]
    fn plan_points_to_the_phase_where_your_team_leads() {
        let early: Phases = [Some(2.0), Some(0.0), Some(-2.0)];
        let late: Phases = [Some(-2.0), Some(0.0), Some(2.0)];
        let p = plan(
            &[
                (1, Some(early)),
                (2, Some(early)),
                (3, Some(early)),
                (5, None),
            ],
            &[(4, Some(late)), (6, Some(late)), (7, Some(late))],
            None,
        );
        assert_eq!((p.ally_count, p.enemy_count), (3, 3));
        assert!(!p.preliminary);
        assert_eq!(p.best.as_deref(), Some("early"));
        assert_eq!(p.worst.as_deref(), Some("late"));
        assert_eq!(p.allies[0], Some(2.0));
        // Times parecidos: nenhuma fase.
        let near: Phases = [Some(1.5), Some(0.0), Some(-1.5)];
        let even = plan(
            &[(1, Some(early)), (2, Some(early)), (3, Some(early))],
            &[(4, Some(near)), (6, Some(near)), (7, Some(near))],
            None,
        );
        assert_eq!((even.best, even.worst), (None, None));
        // Um time sem dado: sem comparação.
        let none = plan(&[(1, Some(early))], &[(4, None)], None);
        assert_eq!((none.best, none.enemy_count), (None, 0));
    }

    #[test]
    fn fewer_than_three_per_side_is_only_preliminary() {
        let early: Phases = [Some(4.0), Some(0.0), Some(-4.0)];
        let late: Phases = [Some(-4.0), Some(0.0), Some(4.0)];
        // 3 aliados, 2 inimigos (um sem dado não conta): números sim, conselho não.
        let p = plan(
            &[(1, Some(early)), (2, Some(early)), (3, Some(early))],
            &[(4, Some(late)), (5, Some(late)), (6, None)],
            None,
        );
        assert!(p.preliminary);
        assert_eq!((p.best, p.worst), (None, None));
        assert_eq!((p.allies[0], p.enemies[0]), (Some(4.0), Some(-4.0)));
        // 1 contra 1, mesmo com diferença grande: preliminar.
        assert!(plan(&[(1, Some(early))], &[(4, Some(late))], None).preliminary);
    }

    #[test]
    fn small_phases_shrink_toward_zero() {
        // Fim com 100 partidas a 70% (campeão a ~50%): encolhe para 1/4 da diferença.
        let time = json!({"1": 3000, "2": 3000, "3": 3000, "4": 3000, "5": 100});
        let win = json!({"1": 1500, "2": 1500, "3": 1500, "4": 1500, "5": 70});
        let overall = 6070.0 / 12100.0 * 100.0;
        let p = phases(&build(overall, time, win)).unwrap();
        let raw = 70.0 - overall;
        assert!((p[2].unwrap() - raw * 100.0 / 400.0).abs() < 1e-9);
        assert!(p[2].unwrap() < raw / 3.0);
    }

    #[test]
    fn tanks_come_from_the_client_roles() {
        let a = crate::assets::sample_assets();
        let tank = a
            .champions
            .values()
            .find(|c| c.roles.iter().any(|r| r == "tank"))
            .map(|c| c.id);
        if let Some(id) = tank {
            assert_eq!(plan(&[(id, None)], &[], Some(&a)).ally_tanks, 1);
        }
        assert_eq!(plan(&[(-5, None)], &[], Some(&a)).ally_tanks, 0);
    }
}
