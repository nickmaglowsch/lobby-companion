//! Os jogadores no placar do fim da partida (pedido explícito do usuário em 2026-12-02, que mudou a
//! regra de antes, "`participantIdentities` nunca é lido"): nome (abre o OP.GG no navegador), elo da
//! solo, WR (da solo quando o cliente dá as derrotas, senão das partidas recentes), main ou novo no
//! campeão e fora da rota. A análise é a do scout (`scout::fetch_player`).
//!
//! Travas:
//! - só partidas **suas** (`career::own_line`), só GET no cliente e **só quando o placar abre** na
//!   janela (nada em segundo plano);
//! - quem o jogo escondia nessa partida (modo streamer, `nameVisibilityType`), se o app viu a partida
//!   (`Shared::last_shown`), fica só com o campeão; perfil que não é `PUBLIC` também; sem o
//!   `gameName`/`tagLine` na resposta, idem;
//! - nomes e PUUIDs só em memória (`CACHE`, as últimas partidas abertas), sem `Debug`, log nem
//!   arquivo; o `profile.json` continua sem nada dos outros. O link do OP.GG só abre com o clique.

use crate::app::Shared;
use crate::lineup::opgg_url;
use crate::scout::{self, Change, Row, Seen, int, past_lane, text, usable_puuid};
use futures_util::future::join_all;
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};

/// Partidas abertas guardadas na memória.
const MAX_CACHED: usize = 8;

/// Um jogador do placar.
#[derive(Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct MatchPlayer {
    pub champion: i64,
    pub ally: bool,
    pub me: bool,
    /// "Nome#TAG"; `None` = escondido pelo jogo ou perfil fechado.
    pub name: Option<String>,
    pub opgg: Option<String>,
    /// Elo, histórico e hábitos (o mesmo do scout). `None` = escondido.
    pub scout: Option<Row>,
}

impl std::fmt::Debug for MatchPlayer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MatchPlayer")
            .field("champion", &self.champion)
            .field("ally", &self.ally)
            .field("named", &self.name.is_some())
            .finish()
    }
}

static CACHE: LazyLock<Mutex<HashMap<i64, Vec<MatchPlayer>>>> = LazyLock::new(Mutex::default);

/// Um participante, ainda com o PUUID (sem `Debug`).
struct Who {
    champion: i64,
    ally: bool,
    me: bool,
    lane: Option<usize>,
    puuid: String,
    name: String,
    tag: String,
}

/// Os dez da partida. `shown` = quem o jogo mostrava (quando o app viu a partida); `None` = não viu.
fn participants(details: &Value, my_puuid: &str, shown: Option<&[(bool, i64)]>) -> Vec<Who> {
    let ids: HashMap<i64, &Value> = details["participantIdentities"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| (int(p, "participantId"), &p["player"]))
        .collect();
    let list = details["participants"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let my_team = list.iter().find_map(|p| {
        let me = ids.get(&int(p, "participantId"))?;
        (!my_puuid.is_empty() && text(me, "puuid") == my_puuid).then(|| int(p, "teamId"))
    });
    let Some(my_team) = my_team else {
        return Vec::new();
    };
    list.iter()
        .map(|p| {
            let player = ids
                .get(&int(p, "participantId"))
                .copied()
                .unwrap_or(&Value::Null);
            let ally = int(p, "teamId") == my_team;
            let champion = int(p, "championId");
            let me = text(player, "puuid") == my_puuid;
            let hidden = !me && shown.is_some_and(|s| !s.contains(&(ally, champion)));
            let (puuid, name, tag) = match hidden {
                true => Default::default(),
                false => (
                    text(player, "puuid").to_string(),
                    text(player, "gameName").trim().to_string(),
                    text(player, "tagLine").trim().to_string(),
                ),
            };
            Who {
                champion,
                ally,
                me,
                lane: past_lane(p),
                puuid,
                name,
                tag,
            }
        })
        .collect()
}

/// Os jogadores da partida `id`, da memória ou do cliente.
pub async fn players(shared: &Arc<Shared>, id: i64) -> Result<Vec<MatchPlayer>, String> {
    if let Some(p) = CACHE.lock().ok().and_then(|c| c.get(&id).cloned()) {
        return Ok(p);
    }
    let missing = || crate::t!("review.unavailable");
    crate::career::own_line(shared, id)
        .await
        .ok_or_else(missing)?;
    let lcu = shared.lcu.read().await.clone();
    let lcu = lcu.ok_or_else(|| crate::t!("err.clientClosed"))?;
    let details = lcu
        .get(&format!("/lol-match-history/v1/games/{id}"))
        .await
        .map_err(|_| missing())?;
    let me = lcu.get("/lol-summoner/v1/current-summoner").await.ok();
    let my_puuid = me.as_ref().map_or("", |m| text(m, "puuid")).to_string();
    let region = lcu
        .get("/riotclient/region-locale")
        .await
        .map(|v| text(&v, "region").to_string())
        .unwrap_or_default();
    let shown = shared
        .last_shown
        .lock()
        .ok()
        .and_then(|l| l.clone())
        .filter(|(game, _)| *game == id)
        .map(|(_, s)| s);
    let who = participants(&details, &my_puuid, shown.as_deref());
    drop(details);
    if who.is_empty() {
        return Err(missing());
    }
    let rows: Mutex<Vec<(bool, i64, Row)>> = Mutex::new(Vec::new());
    let put = |ally: bool, champion: i64, change: Change| {
        if let Ok(mut rows) = rows.lock()
            && let Some((_, _, r)) = rows
                .iter_mut()
                .find(|(a, c, _)| *a == ally && *c == champion)
        {
            change(r);
        }
    };
    let shown_now = |_: bool, _: i64| true;
    let mut out = Vec::new();
    let mut fetches = Vec::new();
    for w in who {
        let usable = usable_puuid(&w.puuid);
        let named = usable && !w.name.is_empty() && !w.tag.is_empty();
        out.push(MatchPlayer {
            champion: w.champion,
            ally: w.ally,
            me: w.me,
            name: named.then(|| format!("{}#{}", w.name, w.tag)),
            opgg: named.then(|| opgg_url(&region, &w.name, &w.tag)).flatten(),
            scout: None,
        });
        if usable {
            let seen = Seen {
                ally: w.ally,
                champion_id: w.champion,
                puuid: w.puuid,
                lane: w.lane,
            };
            if let Ok(mut r) = rows.lock() {
                r.push((w.ally, w.champion, Row::new(&seen)));
            }
            fetches.push(seen);
        }
    }
    join_all(
        fetches
            .into_iter()
            .map(|s| scout::fetch_player(&lcu, None, s, &put, &shown_now)),
    )
    .await;
    let rows = rows.into_inner().unwrap_or_default();
    for p in &mut out {
        let Some((_, _, row)) = rows
            .iter()
            .find(|(a, c, _)| *a == p.ally && *c == p.champion)
        else {
            continue;
        };
        let mut row = row.clone();
        row.finish();
        // Perfil fechado: o scout escondeu; o nome também sai (você continua com o seu).
        if row.hidden && !p.me {
            p.name = None;
            p.opgg = None;
        }
        p.scout = (!row.hidden).then_some(row);
    }
    if let Ok(mut c) = CACHE.lock() {
        if c.len() >= MAX_CACHED {
            c.clear();
        }
        c.insert(id, out.clone());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const ME: &str = "11111111-1111-1111-1111-111111111111";
    const OTHER: &str = "22222222-2222-2222-2222-222222222222";
    const THIRD: &str = "33333333-3333-3333-3333-333333333333";

    fn details() -> Value {
        json!({
            "participants": [
                {"participantId": 1, "teamId": 100, "championId": 10, "stats": {"roleBoundItem": 1200}},
                {"participantId": 2, "teamId": 100, "championId": 20, "stats": {}},
                {"participantId": 6, "teamId": 200, "championId": 30, "stats": {}}
            ],
            "participantIdentities": [
                {"participantId": 1, "player": {"puuid": ME, "gameName": "Eu", "tagLine": "BR1"}},
                {"participantId": 2, "player": {"puuid": OTHER, "gameName": "Aliado", "tagLine": "0001"}},
                {"participantId": 6, "player": {"puuid": THIRD, "gameName": "Inimigo", "tagLine": "BR1"}}
            ]
        })
    }

    #[test]
    fn finds_the_sides_and_hides_who_the_game_hid() {
        let all = participants(&details(), ME, None);
        assert_eq!(all.len(), 3);
        assert!(all[0].me && all[0].ally && all[0].lane == Some(0));
        assert!(all[1].ally && !all[2].ally);
        assert_eq!(all[2].name, "Inimigo");
        // O app viu a partida e o inimigo estava escondido: nem PUUID nem nome.
        let seen = participants(&details(), ME, Some(&[(true, 20)]));
        assert!(seen[2].puuid.is_empty() && seen[2].name.is_empty());
        assert_eq!(seen[1].name, "Aliado");
        // Sem saber quem é você, ninguém.
        assert!(participants(&details(), "", None).is_empty());
    }

    #[test]
    fn names_never_reach_debug() {
        let p = MatchPlayer {
            champion: 1,
            ally: true,
            me: false,
            name: Some("Alguém#BR1".into()),
            opgg: None,
            scout: None,
        };
        assert!(!format!("{p:?}").contains("Alguém"));
    }
}
