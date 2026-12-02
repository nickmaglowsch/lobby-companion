//! Médias por partida do campeão numa lane e num elo (`sidebar.stats` do `build-full`, a tabela
//! "Stats" da página): abates, mortes, ouro, tropas, dano… É a referência das telas inicial e de
//! fim de partida. Vem na mesma resposta do build; aqui a consulta é com o elo exato ("platinum").
//!
//! Conferido em 2026-12-01: `stats` = `[[nome, formato, valor, barra, posição], …]` e `sidebar.time`
//! = partidas por duração (1 = menos de 15 min, 2 = 15–20, …, 7 = 40 ou mais; bate com 6 mil
//! partidas do lol-review). São médias por partida, de vitórias e derrotas juntas: viram taxas por
//! minuto com a duração média dessas faixas. Não há visão, CS aos 10 nem distribuição.

use super::{Lolalytics, Query};
use serde::Serialize;
use serde_json::Value;

/// Abaixo disso a média não diz nada.
pub const MIN_GAMES: u64 = 300;
/// Minutos no meio de cada faixa de duração (a soma ponderada dá 29,8 nas partidas conferidas).
const BUCKETS: [f64; 7] = [13.0, 17.5, 22.5, 27.5, 32.5, 37.5, 43.0];

/// Quanto cada total cresce com a duração da partida: total ∝ duração^expoente. Sem isso, uma partida
/// de 17 min parece "abaixo" da média de 30 (o dano por minuto quase dobra até lá). Medido em
/// 2026-12-01 por regressão log-log: ouro, CS e abates em 14.887 ranqueadas, dano e visão em 144.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stat {
    Cs,
    Gold,
    Damage,
    Takedowns,
    Deaths,
    Vision,
}

impl Stat {
    fn growth(self) -> f64 {
        match self {
            Self::Cs => 0.94,
            Self::Gold => 1.11,
            Self::Damage => 1.64,
            Self::Takedowns | Self::Deaths => 1.18,
            Self::Vision => 1.49,
        }
    }

    /// Um total feito em `from` minutos, levado para uma partida de `to` minutos.
    pub fn scale(self, total: f64, from: f64, to: f64) -> f64 {
        total * (to / from.max(1.0)).powf(self.growth())
    }
}

/// Valores médios de uma partida.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Averages {
    pub n: u64,
    /// Duração média em minutos.
    pub minutes: f64,
    pub kills: f64,
    pub deaths: f64,
    pub assists: f64,
    pub gold: f64,
    /// Tropas + monstros.
    pub cs: f64,
    /// Dano a campeões.
    pub damage: f64,
    pub taken: f64,
}

impl Averages {
    /// O total médio numa partida de `minutes` minutos. `None` = o lolalytics não tem (visão).
    pub fn expected(&self, stat: Stat, minutes: f64) -> Option<f64> {
        let total = match stat {
            Stat::Cs => self.cs,
            Stat::Gold => self.gold,
            Stat::Damage => self.damage,
            Stat::Takedowns => self.kills + self.assists,
            Stat::Deaths => self.deaths,
            Stat::Vision => return None,
        };
        (total > 0.0).then(|| stat.scale(total, self.minutes, minutes))
    }
}

pub fn parse(v: &Value) -> Option<Averages> {
    let stats = v.pointer("/sidebar/stats/stats")?.as_array()?;
    let get = |name: &str| {
        stats
            .iter()
            .find(|row| row.get(0).and_then(Value::as_str) == Some(name))
            .and_then(|row| row.get(2)?.as_f64())
    };
    let time = v.pointer("/sidebar/time/time")?.as_object()?;
    let (mut games, mut minutes) = (0.0, 0.0);
    for (i, mid) in BUCKETS.iter().enumerate() {
        let n = time
            .get(&(i + 1).to_string())
            .and_then(Value::as_f64)
            .unwrap_or(0.0);
        games += n;
        minutes += n * mid;
    }
    if games <= 0.0 {
        return None;
    }
    Some(Averages {
        n: v.pointer("/header/n").and_then(Value::as_u64).unwrap_or(0),
        minutes: minutes / games,
        kills: get("kills")?,
        deaths: get("deaths")?,
        assists: get("assists")?,
        gold: get("gold")?,
        cs: get("minions")? + get("jungleCS")?,
        damage: get("damage")?,
        taken: get("damageTaken")?,
    })
}

/// Elo exato do lolalytics a mirar para quem está em `tier`: o próximo. Sem elo, Prata (o meio da
/// distribuição). Do Desafiante não se sobe.
pub fn next_tier(tier: &str) -> &'static str {
    match tier {
        "IRON" => "bronze",
        "BRONZE" => "silver",
        "SILVER" => "gold",
        "GOLD" => "platinum",
        "PLATINUM" => "emerald",
        "EMERALD" => "diamond",
        "DIAMOND" => "master",
        "MASTER" => "grandmaster",
        "GRANDMASTER" | "CHALLENGER" => "challenger",
        _ => "silver",
    }
}

/// Elos que a janela pode escolher para comparar, como o lolalytics escreve.
pub const TIERS: [&str; 10] = [
    "iron",
    "bronze",
    "silver",
    "gold",
    "platinum",
    "emerald",
    "diamond",
    "master",
    "grandmaster",
    "challenger",
];

/// O elo pedido pela janela, se for um de `TIERS`.
pub fn known_tier(tier: &str) -> Option<&'static str> {
    TIERS.iter().copied().find(|t| *t == tier)
}

/// Referência pronta: as médias e de onde vieram.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Reference {
    /// Elo do lolalytics ("platinum"; "master_plus" quando o alvo não tem partidas que cheguem).
    pub tier: String,
    pub averages: Averages,
    pub page_url: String,
}

/// Médias do campeão na lane no elo `tier`, dos últimos 30 dias (amostra estável mesmo com o patch
/// recém-saído). Uma requisição; nos elos com pouca gente, outra no Mestre+.
pub async fn fetch(
    lola: &Lolalytics,
    slug: &str,
    lane: &str,
    tier: &str,
) -> Result<Option<Reference>, String> {
    let fallback = matches!(tier, "grandmaster" | "challenger").then_some("master_plus");
    for tier in [Some(tier), fallback].into_iter().flatten() {
        let q = Query {
            slug: slug.to_string(),
            lane: Some(lane.to_string()),
            tier: tier.to_string(),
            region: "all".into(),
            patch: Some("30".into()),
            ..Default::default()
        };
        let data = lola.get(&q).await?.data;
        if let Some(a) = parse(&data).filter(|a| a.n >= MIN_GAMES) {
            return Ok(Some(Reference {
                tier: tier.to_string(),
                averages: a,
                page_url: q.page_url(),
            }));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Números inventados, com o formato da resposta.
    fn fixture() -> Value {
        json!({
            "header": {"n": 4000},
            "sidebar": {
                "stats": {"stats": [
                    ["damage", 1, 24000, 55.7, 12], ["damageTaken", 1, 30000, 40.0, 32],
                    ["kills", 0, 9.0, 76.0, 10], ["deaths", 0, 6.0, 56.0, 21], ["assists", 0, 7.0, 18.0, 61],
                    ["gold", 1, 12000, 91.0, 5], ["minions", 0, 30.0, 54.0, 20], ["jungleCS", 0, 180.0, 91.0, 2]
                ], "count": 80},
                "time": {"time": {"4": 1000, "5": 1000}, "timeWin": {}}
            }
        })
    }

    #[test]
    fn only_known_tiers() {
        assert_eq!(known_tier("diamond"), Some("diamond"));
        assert_eq!(known_tier("DIAMOND"), None);
        assert_eq!(known_tier("../x"), None);
    }

    #[test]
    fn parses_sidebar() {
        let a = parse(&fixture()).unwrap();
        assert_eq!((a.n, a.minutes), (4000, 30.0));
        assert_eq!((a.cs, a.gold, a.deaths), (210.0, 12000.0, 6.0));
        assert_eq!((a.damage, a.taken), (24000.0, 30000.0));
    }

    #[test]
    fn totals_follow_the_duration() {
        let a = parse(&fixture()).unwrap();
        assert_eq!(a.expected(Stat::Gold, 30.0), Some(12000.0));
        // Em 15 min: menos da metade do dano, mais da metade do CS.
        assert!(a.expected(Stat::Damage, 15.0).unwrap() < 24000.0 * 0.35);
        assert!(a.expected(Stat::Cs, 15.0).unwrap() > 210.0 * 0.5);
        assert_eq!(a.expected(Stat::Vision, 30.0), None);
    }

    #[test]
    fn missing_pieces_give_nothing() {
        assert!(parse(&json!({"header": {"n": 10}})).is_none());
        let mut v = fixture();
        v["sidebar"]["time"]["time"] = json!({});
        assert!(parse(&v).is_none());
        let mut v = fixture();
        v["sidebar"]["stats"]["stats"] = json!([["kills", 0, 9.0, 1, 1]]);
        assert!(parse(&v).is_none());
    }

    #[test]
    fn targets_the_next_tier() {
        assert_eq!(next_tier("GOLD"), "platinum");
        assert_eq!(next_tier("DIAMOND"), "master");
        assert_eq!(next_tier("CHALLENGER"), "challenger");
        assert_eq!(next_tier(""), "silver");
    }
}
