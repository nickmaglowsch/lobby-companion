//! Tier list navegável: os campeões de uma lane (ou do ARAM) no elo escolhido, com a faixa e a
//! posição que o lolalytics dá (`ep=list`). Uma requisição por lane × elo, só no clique, com o cache
//! de 6 h e o ritmo de sempre; região e período são os das configurações.

use crate::app::Shared;
use crate::lola::extra::{TierEntry, TierList, parse_list};
use crate::lola::{Ep, Query};
use serde::Serialize;

/// Lanes do lolalytics.
const LANES: [&str; 5] = ["top", "jungle", "middle", "bottom", "support"];

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct View {
    /// Vazia no ARAM.
    pub lane: String,
    pub aram: bool,
    /// WR médio da lane (acima de 50 no lolalytics).
    pub avg_wr: f64,
    /// Na ordem da tier list.
    pub entries: Vec<TierEntry>,
    pub page_url: String,
    /// Veio do cache vencido, porque o site falhou.
    pub warning: Option<String>,
}

/// Só quem tem posição na tier list: o resto quase não joga na lane.
fn ranked(list: TierList) -> Vec<TierEntry> {
    let mut out: Vec<TierEntry> = list.entries.into_values().filter(|e| e.rank > 0).collect();
    out.sort_by_key(|e| (e.rank, e.id));
    out
}

fn query(lane: Option<String>, tier: String, region: String, patch: Option<String>) -> Query {
    let aram = lane.is_none();
    let q = Query {
        ep: Ep::List,
        lane,
        tier,
        region,
        patch,
        ..Default::default()
    };
    if aram { q.into_aram() } else { q }
}

/// `lane` vazia = ARAM (sem elo: lá o lolalytics usa todos).
pub async fn get(shared: &Shared, lane: Option<String>, tier: String) -> Result<View, String> {
    let unavailable = |e: String| crate::t!("tierList.unavailable", error = e);
    if let Some(l) = lane.as_deref()
        && !LANES.contains(&l)
    {
        return Err(unavailable(l.to_string()));
    }
    let (region, patch) = {
        let s = shared.settings.lock().await;
        (s.region.clone(), s.patch_opt())
    };
    let q = query(lane, tier, region, patch);
    let fetched = shared.lola.get(&q).await.map_err(unavailable)?;
    let list = parse_list(&fetched.data).map_err(unavailable)?;
    Ok(View {
        page_url: q.page_url(),
        aram: q.aram,
        lane: q.lane.unwrap_or_default(),
        avg_wr: list.avg_wr,
        entries: ranked(list),
        warning: fetched.stale_warning,
    })
}

/// `--tiers [lane|aram] [elo]`: a tier list (só o lolalytics).
pub async fn cli(lane: String, tier: String) {
    let lane = (lane != "aram").then_some(lane);
    let q = query(lane, tier, "all".into(), None);
    let lola = crate::lola::Lolalytics::new(std::env::temp_dir().join("lobby-companion-cli"));
    match lola.get(&q).await.and_then(|f| parse_list(&f.data)) {
        Err(e) => println!("erro: {e}"),
        Ok(list) => {
            let (all, avg) = (list.entries.len(), list.avg_wr);
            let rows = ranked(list);
            println!("{} de {all} campeões, WR médio {avg:.2}", rows.len());
            println!("{}", q.page_url());
            for e in rows.iter().take(15).chain(rows.last()) {
                println!(
                    "#{} faixa {} campeão {} WR {:.2} PR {:.2} BR {:.2} lane {:.1}% n {}",
                    e.rank, e.tier, e.id, e.wr, e.pr, e.br, e.pct_lane, e.games
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn keeps_the_ranked_champions_in_order() {
        let entry = |rank: u64, tier: u64, wr: f64| {
            json!({"rank": rank, "tier": tier, "lane": "jungle", "wr": wr, "pr": 2.0, "br": 1.0,
                   "games": 900, "pctLane": 80.0, "defaultLane": "jungle"})
        };
        let list = parse_list(&json!({"avgWr": 51.0, "cid": {
            "31": entry(2, 1, 53.0), "64": entry(1, 1, 52.0),
            "99": entry(0, 0, 60.0), "254": entry(40, 8, 50.0),
        }}))
        .unwrap();
        let rows = ranked(list);
        assert_eq!(
            rows.iter().map(|e| (e.id, e.tier)).collect::<Vec<_>>(),
            [(64, 1), (31, 1), (254, 8)]
        );
    }

    #[test]
    fn aram_has_no_lane_or_tier() {
        let q = query(None, "master_plus".into(), "br".into(), None);
        assert!(q.aram && q.lane.is_none());
        assert_eq!(q.tier, "all");
        let lane = Some("top".to_string());
        let q = query(lane, "master_plus".into(), "br".into(), Some("7".into()));
        assert_eq!(
            q.api_url(),
            "https://a1.lolalytics.com/mega/?ep=list&v=1&lane=top&tier=master_plus&queue=ranked&region=br&patch=7"
        );
    }
}
