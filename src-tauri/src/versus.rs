//! Comparação ao vivo: o seu CS, abates + assistências e mortes **agora** contra a média do campeão
//! na sua rota em outro elo (`lola/averages.rs`), no mesmo minuto. Os seus números são os que o placar
//! mostra; a média é fixa, de antes da partida. Nada de nota, elo estimado ou MMR (a Riot proíbe).
//!
//! O lolalytics só dá o total da partida inteira, e a regra por duração do `averages.rs` não serve
//! dentro dela: aos 10 min diria de 40 a 80% a mais de abates + assistências que o real. Daí a curva,
//! medida em 2026-12-01: a forma por rota em 144 ranqueadas com timeline e o nível corrigido pelo de
//! 14.840 ranqueadas (CS e abates por time).

use crate::live::Player;
use crate::lola::averages::{Averages, Reference, Stat};
use crate::review::Verdict;
use serde::Serialize;

/// Antes disto a partida não diz nada (e a curva não foi medida).
pub const START: f64 = 5.0;
/// Elos que se podem escolher para comparar (os exatos do lolalytics).
pub use crate::lola::averages::TIERS;
/// Posição na API da partida → lane do lolalytics.
const LANES: [(&str, &str); 5] = [
    ("TOP", "top"),
    ("JUNGLE", "jungle"),
    ("MIDDLE", "middle"),
    ("BOTTOM", "bottom"),
    ("UTILITY", "support"),
];
/// Duração média das partidas em que a curva foi medida.
const BASE: f64 = 30.36;
const MINUTES: [f64; 9] = [5.0, 8.0, 10.0, 12.0, 15.0, 20.0, 25.0, 30.0, 35.0];
/// Parte do total de uma partida de `BASE` minutos já feita em cada minuto de `MINUTES`, por rota.
type Curve = [[f64; 9]; 5];
const CS: Curve = [
    [
        0.137, 0.242, 0.315, 0.390, 0.499, 0.683, 0.855, 1.001, 1.163,
    ],
    [
        0.167, 0.268, 0.338, 0.407, 0.516, 0.691, 0.856, 1.003, 1.142,
    ],
    [
        0.155, 0.269, 0.341, 0.415, 0.519, 0.703, 0.863, 1.012, 1.150,
    ],
    [
        0.145, 0.253, 0.326, 0.391, 0.489, 0.671, 0.832, 0.992, 1.151,
    ],
    [
        0.179, 0.313, 0.402, 0.485, 0.584, 0.717, 0.847, 1.004, 1.160,
    ],
];
const TAKEDOWNS: Curve = [
    [
        0.057, 0.111, 0.156, 0.191, 0.263, 0.450, 0.677, 0.920, 1.126,
    ],
    [
        0.047, 0.111, 0.166, 0.226, 0.332, 0.523, 0.733, 0.943, 1.156,
    ],
    [
        0.043, 0.097, 0.147, 0.197, 0.290, 0.478, 0.691, 0.930, 1.140,
    ],
    [
        0.074, 0.143, 0.195, 0.258, 0.350, 0.523, 0.728, 0.918, 1.127,
    ],
    [
        0.068, 0.132, 0.181, 0.250, 0.343, 0.533, 0.731, 0.937, 1.125,
    ],
];
const DEATHS: Curve = [
    [
        0.100, 0.198, 0.253, 0.304, 0.401, 0.593, 0.759, 0.930, 1.114,
    ],
    [
        0.050, 0.105, 0.162, 0.221, 0.320, 0.526, 0.735, 0.919, 1.111,
    ],
    [
        0.081, 0.157, 0.226, 0.286, 0.389, 0.571, 0.760, 0.944, 1.124,
    ],
    [
        0.091, 0.170, 0.235, 0.314, 0.431, 0.612, 0.798, 0.996, 1.152,
    ],
    [
        0.083, 0.166, 0.221, 0.301, 0.407, 0.589, 0.791, 1.001, 1.158,
    ],
];

/// Um número seu e o da média agora.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    /// "cs", "takedowns" ou "deaths".
    pub id: &'static str,
    pub mine: u32,
    pub reference: f64,
    /// `Even` = dentro da variação normal entre partidas.
    pub verdict: Verdict,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct View {
    /// Elo da média ("platinum", "master_plus").
    pub tier: String,
    pub lines: Vec<Line>,
}

/// Lane do lolalytics da posição da API da partida (`None` = sem posição: personalizada, treino).
pub fn lane(position: &str) -> Option<&'static str> {
    LANES
        .iter()
        .find(|(api, _)| *api == position)
        .map(|(_, lane)| *lane)
}

/// Parte do total da partida já feita no minuto `m` (a reta entre os pontos medidos).
fn fraction(curve: &Curve, lane: usize, stat: Stat, m: f64) -> f64 {
    let row = &curve[lane];
    let last = MINUTES.len() - 1;
    if m >= MINUTES[last] {
        return stat.scale(row[last], MINUTES[last], m);
    }
    let i = MINUTES.iter().rposition(|x| *x <= m).unwrap_or(0);
    let (a, b) = (MINUTES[i], MINUTES[i + 1]);
    row[i] + (row[i + 1] - row[i]) * ((m - a) / (b - a)).clamp(0.0, 1.0)
}

/// Parte do CS de uma partida de `BASE` minutos já feita no minuto `m`, pela rota (índice de
/// `scout::LANES`): a forma da curva, para espalhar um total pela partida. Antes do primeiro ponto
/// medido, a reta desde o zero.
pub fn cs_share(lane: usize, m: f64) -> f64 {
    let lane = lane.min(CS.len() - 1);
    if m < MINUTES[0] {
        return CS[lane][0] * (m / MINUTES[0]).max(0.0);
    }
    fraction(&CS, lane, Stat::Cs, m)
}

/// CS no minuto `m` de quem fechou uma partida de `end` minutos com `total`, seguindo a forma da
/// curva da rota (`cs_share`). A regra por duração do `averages.rs` daria CS demais no começo.
pub fn cs_along(total: f64, lane: usize, end: f64, m: f64) -> f64 {
    total * cs_share(lane, m) / cs_share(lane, end).max(1e-9)
}

/// O que a média tem no minuto `m`.
fn expected(a: &Averages, lane: usize, stat: Stat, m: f64) -> Option<f64> {
    let curve = match stat {
        Stat::Cs => &CS,
        Stat::Takedowns => &TAKEDOWNS,
        Stat::Deaths => &DEATHS,
        _ => return None,
    };
    Some(a.expected(stat, BASE)? * fraction(curve, lane, stat, m))
}

/// Desvio normal entre partidas, pelo valor médio (das mesmas 144 ranqueadas).
fn spread(stat: Stat, mean: f64) -> f64 {
    match stat {
        Stat::Cs => 2.5 + 0.17 * mean,
        Stat::Takedowns => (mean + mean * mean / 8.0).sqrt(),
        _ => mean.sqrt(),
    }
}

/// Só vira bom ou ruim o que 1 em cada 4 partidas passa (0,67 desvio).
fn verdict(stat: Stat, mine: f64, mean: f64) -> Verdict {
    let diff = if stat == Stat::Deaths {
        mean - mine
    } else {
        mine - mean
    };
    let cut = 0.67 * spread(stat, mean);
    if diff >= cut {
        Verdict::Good
    } else if diff <= -cut {
        Verdict::Bad
    } else {
        Verdict::Even
    }
}

/// Posição do suporte na API da partida.
const SUPPORT: &str = "UTILITY";

/// A comparação que o overlay mostra: a de `view`, mas o suporte não é medido pelo CS (ter mais
/// que a média costuma ser o farm do atirador); abates + assistências e mortes ficam.
pub fn live_view(me: &Player, seconds: f64, reference: &Reference) -> Option<View> {
    let mut v = view(me, seconds, reference)?;
    if me.position == SUPPORT {
        v.lines.retain(|l| l.id != "cs");
    }
    (!v.lines.is_empty()).then_some(v)
}

/// Você agora contra a média. `None` = cedo demais ou sem rota.
pub fn view(me: &Player, seconds: f64, reference: &Reference) -> Option<View> {
    let minute = seconds / 60.0;
    let lane = LANES.iter().position(|(api, _)| *api == me.position)?;
    if minute < START {
        return None;
    }
    let lines = [
        ("cs", Stat::Cs, me.cs),
        ("takedowns", Stat::Takedowns, me.kills + me.assists),
        ("deaths", Stat::Deaths, me.deaths),
    ]
    .into_iter()
    .filter_map(|(id, stat, mine)| {
        let mean = expected(&reference.averages, lane, stat, minute)?;
        Some(Line {
            id,
            mine,
            reference: mean,
            verdict: verdict(stat, f64::from(mine), mean),
        })
    })
    .collect::<Vec<_>>();
    (!lines.is_empty()).then(|| View {
        tier: reference.tier.clone(),
        lines,
    })
}

/// Comparação de exemplo do modo de ajuste.
pub fn preview() -> View {
    let line = |id, mine, reference, verdict| Line {
        id,
        mine,
        reference,
        verdict,
    };
    View {
        tier: "platinum".into(),
        lines: vec![
            line("cs", 112, 94.4, Verdict::Good),
            line("takedowns", 5, 4.2, Verdict::Even),
            line("deaths", 4, 2.1, Verdict::Bad),
        ],
    }
}

/// `--versus [campeão] [lane] [elo]`: a média em cada minuto (só o lolalytics).
pub async fn cli(slug: String, lane: String, tier: String) {
    let Some(index) = LANES.iter().position(|(_, l)| *l == lane) else {
        return println!("lane: top, jungle, middle, bottom ou support");
    };
    let lola = crate::lola::Lolalytics::new(std::env::temp_dir().join("lobby-companion-cli"));
    match crate::lola::averages::fetch(&lola, &slug, &lane, &tier).await {
        Err(e) => println!("erro: {e}"),
        Ok(None) => println!("poucas partidas"),
        Ok(Some(r)) => {
            println!("{} {:?}", r.tier, r.averages);
            for m in MINUTES.into_iter().chain([40.0]) {
                let at = |s| expected(&r.averages, index, s, m).unwrap_or(0.0);
                println!(
                    "{m:>2} min: CS {:.1}, abates + assistências {:.1}, mortes {:.1}",
                    at(Stat::Cs),
                    at(Stat::Takedowns),
                    at(Stat::Deaths)
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live::Team;

    fn reference() -> Reference {
        Reference {
            tier: "platinum".into(),
            averages: Averages {
                n: 4000,
                minutes: BASE,
                kills: 6.0,
                deaths: 6.0,
                assists: 8.0,
                gold: 12000.0,
                cs: 200.0,
                damage: 20000.0,
                taken: 20000.0,
            },
            page_url: String::new(),
        }
    }

    fn me(position: &str, cs: u32, kda: [u32; 3]) -> Player {
        Player {
            alias: "Chogath".into(),
            team: Team::Order,
            position: position.into(),
            items: Vec::new(),
            cs,
            kills: kda[0],
            deaths: kda[1],
            assists: kda[2],
            ward_score: 0.0,
            dead: false,
            spells: Default::default(),
            hidden: false,
            level: 1,
        }
    }

    fn mean(position: &str, minute: f64, id: &str) -> f64 {
        let v = view(&me(position, 0, [0; 3]), minute * 60.0, &reference()).unwrap();
        v.lines.iter().find(|l| l.id == id).unwrap().reference
    }

    #[test]
    fn follows_the_measured_curve() {
        assert!((mean("JUNGLE", 10.0, "cs") - 200.0 * 0.338).abs() < 0.01);
        // Entre dois pontos, a reta.
        assert!((mean("JUNGLE", 9.0, "cs") - 200.0 * (0.268 + 0.338) / 2.0).abs() < 0.01);
        assert!((mean("TOP", 10.0, "takedowns") - 14.0 * 0.156).abs() < 0.01);
        // Depois do último ponto continua crescendo, sem salto.
        assert!((mean("TOP", 35.01, "cs") - mean("TOP", 34.99, "cs")).abs() < 0.2);
        assert!(mean("TOP", 45.0, "cs") > mean("TOP", 35.0, "cs") * 1.2);
        // A regra por duração (partidas inteiras) daria muito mais abates cedo.
        let whole = reference()
            .averages
            .expected(Stat::Takedowns, 10.0)
            .unwrap();
        assert!(whole > mean("TOP", 10.0, "takedowns") * 1.5);
    }

    #[test]
    fn every_curve_only_goes_up() {
        for row in [CS, TAKEDOWNS, DEATHS].iter().flatten() {
            assert!(row.windows(2).all(|w| w[0] < w[1]), "{row:?}");
        }
    }

    #[test]
    fn needs_a_lane_and_five_minutes() {
        let r = reference();
        assert!(view(&me("JUNGLE", 30, [0; 3]), 299.0, &r).is_none());
        assert!(view(&me("JUNGLE", 30, [0; 3]), 300.0, &r).is_some());
        assert!(view(&me("", 30, [0; 3]), 900.0, &r).is_none());
        assert!(view(&me("NONE", 30, [0; 3]), 900.0, &r).is_none());
        assert_eq!(lane("UTILITY"), Some("support"));
        assert_eq!(lane("NONE"), None);
    }

    #[test]
    fn only_marks_what_is_out_of_the_usual() {
        use Verdict::{Bad, Even, Good};
        let verdicts = |cs, kda| {
            let v = view(&me("JUNGLE", cs, kda), 600.0, &reference()).unwrap();
            v.lines.iter().map(|l| l.verdict).collect::<Vec<_>>()
        };
        // Média aos 10: 67,6 de CS, 2,3 abates + assistências e 1,0 morte.
        assert_eq!(verdicts(68, [1, 1, 1]), [Even, Even, Even]);
        assert_eq!(verdicts(85, [3, 0, 2]), [Good, Good, Good]);
        // Nas mortes, mais é pior.
        assert_eq!(verdicts(50, [0, 3, 0]), [Bad, Bad, Bad]);
    }

    #[test]
    fn support_is_not_judged_on_cs() {
        let ids = |pos| {
            let v = live_view(&me(pos, 120, [1, 1, 6]), 900.0, &reference()).unwrap();
            v.lines.iter().map(|l| l.id).collect::<Vec<_>>()
        };
        assert_eq!(ids("UTILITY"), ["takedowns", "deaths"]);
        // As outras rotas continuam com o CS.
        for pos in ["TOP", "JUNGLE", "MIDDLE", "BOTTOM"] {
            assert_eq!(ids(pos), ["cs", "takedowns", "deaths"], "{pos}");
        }
    }

    #[test]
    fn missing_numbers_stay_out() {
        let mut r = reference();
        r.averages.cs = 0.0;
        let v = view(&me("JUNGLE", 68, [1, 1, 1]), 600.0, &r).unwrap();
        assert_eq!(
            v.lines.iter().map(|l| l.id).collect::<Vec<_>>(),
            ["takedowns", "deaths"]
        );
    }
}
