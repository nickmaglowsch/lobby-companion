//! Os dois times na janela principal, ao lado da build (pedido do usuário em 2026-12-02): a
//! miniatura do campeão de cada um e, **só com a partida começando** (`GameStart`/`InProgress`/
//! `Reconnect`), o Riot ID de quem o jogo mostra; clicar no nome abre o perfil dele no OP.GG, no
//! navegador. Na seleção de campeões a janela só mostra campeões (`Snapshot.allyPicks`/`enemyPicks`):
//! a Riot esconde os nomes ali e o app nunca os lê.
//!
//! Travas, as mesmas do scout (`scout.rs`):
//! - só `teamOne`/`teamTwo` da sessão do gameflow; **nunca `playerChampionSelections`**, que traz quem o
//!   modo streamer esconde, com o PUUID;
//! - nome só de quem tem `nameVisibilityType` visível, PUUID utilizável e perfil `PUBLIC`; os outros
//!   ficam só com o campeão (quem falta na lista vira só uma contagem);
//! - só GET no cliente. O PUUID vive só nesta busca; o nome fica no `Snapshot` (memória), sem `Debug`,
//!   log nem arquivo. Nada vai para fora do PC: quem abre o OP.GG é o jogador, com o clique.

use crate::lcu::Lcu;
use crate::live::Team;
use crate::scout::{LANES, int, lane_index, text, usable_puuid, visible};
use serde::Serialize;
use serde_json::Value;
use std::time::Duration;

#[derive(Clone, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Member {
    pub champion_id: i64,
    /// Lane do app ("top"…), quando a sessão diz.
    pub lane: Option<&'static str>,
    pub me: bool,
    /// "Nome#TAG", só de quem o jogo mostra e tem perfil público.
    pub name: Option<String>,
    /// O perfil no OP.GG (só com o nome e numa região que o OP.GG tem).
    pub opgg: Option<String>,
    /// O jogo mostra este jogador (`nameVisibilityType`): o placar do fim só identifica quem estava assim.
    #[serde(skip)]
    pub visible: bool,
}

/// Sem o nome de propósito.
impl std::fmt::Debug for Member {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Member")
            .field("champion_id", &self.champion_id)
            .field("lane", &self.lane)
            .field("me", &self.me)
            .field("named", &self.name.is_some())
            .finish()
    }
}

#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Lineup {
    /// A partida (`gameData.gameId`), para o placar do fim saber quem o jogo escondia.
    #[serde(skip)]
    pub game_id: i64,
    /// O seu lado (`teamOne` = azul), para o overlay achar você quando os dois times têm o mesmo
    /// campeão (às cegas).
    #[serde(skip)]
    pub side: Option<Team>,
    /// Os nomes ainda estão chegando.
    pub loading: bool,
    /// O seu time, com você.
    pub allies: Vec<Member>,
    pub enemies: Vec<Member>,
    /// Quem o jogo esconde (modo streamer): só a contagem.
    pub hidden_allies: u32,
    pub hidden_enemies: u32,
}

/// Região do cliente (`/riotclient/region-locale`) → a do endereço do OP.GG.
fn opgg_region(region: &str) -> Option<&'static str> {
    Some(match region.to_ascii_uppercase().as_str() {
        "BR" | "BR1" => "br",
        "NA" | "NA1" => "na",
        "EUW" | "EUW1" => "euw",
        "EUNE" | "EUN1" => "eune",
        "KR" | "KR1" => "kr",
        "JP" | "JP1" => "jp",
        "LAN" | "LA1" => "lan",
        "LAS" | "LA2" => "las",
        "OCE" | "OC1" => "oce",
        "TR" | "TR1" => "tr",
        "RU" => "ru",
        "ME" | "ME1" => "me",
        "SG" | "SG2" => "sg",
        "PH" | "PH2" => "ph",
        "TH" | "TH2" => "th",
        "TW" | "TW2" => "tw",
        "VN" | "VN2" => "vn",
        _ => return None,
    })
}

/// O endereço do perfil, com o Riot ID codificado no caminho.
pub fn opgg_url(region: &str, name: &str, tag: &str) -> Option<String> {
    let region = opgg_region(region)?;
    if name.trim().is_empty() || tag.trim().is_empty() {
        return None;
    }
    let mut url = reqwest::Url::parse("https://op.gg/lol/summoners/").ok()?;
    url.path_segments_mut()
        .ok()?
        .pop_if_empty()
        .push(region)
        .push(&format!("{name}-{tag}"));
    Some(url.into())
}

/// A página de uma partida sua no OP.GG (com os dez jogadores): o seu perfil + `matches/{id}/{fim}`.
pub fn opgg_match_url(region: &str, name: &str, tag: &str, id: &str, end: i64) -> Option<String> {
    if !crate::opgg::link_id(id) || end <= 0 {
        return None;
    }
    let mut url = reqwest::Url::parse(&opgg_url(region, name, tag)?).ok()?;
    url.path_segments_mut()
        .ok()?
        .push("matches")
        .push(id)
        .push(&end.to_string());
    Some(url.into())
}

/// Nome#tag de uma resposta do cliente (sem nome, nada).
fn riot_id(v: &Value) -> Option<(String, String)> {
    let (name, tag) = (text(v, "gameName").trim(), text(v, "tagLine").trim());
    (!name.is_empty() && !tag.is_empty()).then(|| (name.to_string(), tag.to_string()))
}

/// Um jogador visível da sessão, ainda com o PUUID (sem `Debug`).
struct Seen {
    ally: bool,
    index: usize,
    puuid: String,
}

/// Os dois times de uma sessão de partida: o quadro (só campeões) e quem pode ter o nome lido.
/// `None` = a sessão ainda não tem os times ou não dá para saber o seu lado.
fn teams(session: &Value, my_puuid: &str) -> Option<(Lineup, Vec<Seen>)> {
    if !matches!(
        text(session, "phase"),
        "GameStart" | "InProgress" | "Reconnect"
    ) {
        return None;
    }
    let data = session.get("gameData")?;
    let one = data.get("teamOne")?.as_array()?;
    let two = data.get("teamTwo")?.as_array()?;
    let me = |p: &Value| !my_puuid.is_empty() && text(p, "puuid") == my_puuid;
    let (allies, others, my_side) = if one.iter().any(me) {
        (one, two, Team::Order)
    } else if two.iter().any(me) {
        (two, one, Team::Chaos)
    } else {
        return None;
    };
    if others.is_empty() || others.iter().any(|p| int(p, "championId") <= 0) {
        return None;
    }
    let mut seen = Vec::new();
    let mut side = |list: &[Value], ally: bool| -> Vec<Member> {
        list.iter()
            .enumerate()
            .map(|(index, p)| {
                let mine = me(p);
                let shown = mine || (visible(p) && usable_puuid(text(p, "puuid")));
                if !mine && shown {
                    seen.push(Seen {
                        ally,
                        index,
                        puuid: text(p, "puuid").to_string(),
                    });
                }
                Member {
                    champion_id: int(p, "championId"),
                    lane: lane_index(text(p, "selectedPosition")).map(|i| LANES[i]),
                    me: mine,
                    visible: shown,
                    ..Default::default()
                }
            })
            .collect()
    };
    let mut lineup = Lineup {
        game_id: int(data, "gameId"),
        side: Some(my_side),
        loading: true,
        allies: side(allies, true),
        enemies: side(others, false),
        ..Default::default()
    };
    // Personalizada: faltar gente é normal.
    let custom = data.get("isCustomGame").and_then(Value::as_bool) == Some(true);
    let size = u32::try_from(int(&data["queue"], "numPlayersPerTeam")).unwrap_or(0);
    let missing = |n: usize| match custom {
        true => 0,
        false => size.saturating_sub(u32::try_from(n).unwrap_or(u32::MAX)),
    };
    lineup.hidden_allies = missing(lineup.allies.len());
    lineup.hidden_enemies = missing(lineup.enemies.len());
    Some((lineup, seen))
}

/// Quem o jogo mostrava numa partida: (`gameId`, [(seu time?, campeão)]). Sem nomes.
pub type Shown = (i64, Vec<(bool, i64)>);

impl Lineup {
    /// Quem o jogo mostrava, sem nome: (seu time?, campeão). Fica para o placar do fim da partida.
    pub fn shown(&self) -> Shown {
        let side = |list: &[Member], ally: bool| {
            list.iter()
                .filter(|m| m.visible)
                .map(move |m| (ally, m.champion_id))
                .collect::<Vec<_>>()
        };
        let mut out = side(&self.allies, true);
        out.extend(side(&self.enemies, false));
        (self.game_id, out)
    }
}

/// Na ordem do placar quando a lane de todos é conhecida; senão a do cliente.
fn ordered(mut lineup: Lineup) -> Lineup {
    for list in [&mut lineup.allies, &mut lineup.enemies] {
        if list.iter().all(|m| m.lane.is_some()) {
            list.sort_by_key(|m| LANES.iter().position(|l| Some(*l) == m.lane));
        }
    }
    lineup
}

/// GET que descarta o erro (o texto dele traz o caminho, com o PUUID).
async fn get(lcu: &Lcu, path: &str) -> Option<Value> {
    lcu.get(path).await.ok()
}

/// Espera a sessão ter os times e lê os nomes de quem pode. `show` recebe o quadro a cada passo
/// (primeiro só campeões); `running` diz se a partida continua.
pub async fn run(lcu: Lcu, running: impl Fn() -> bool, show: impl Fn(Lineup)) {
    let mine = get(&lcu, "/lol-summoner/v1/current-summoner").await;
    let my_puuid = mine.as_ref().map_or("", |m| text(m, "puuid")).to_string();
    let region = get(&lcu, "/riotclient/region-locale")
        .await
        .map(|v| text(&v, "region").to_string())
        .unwrap_or_default();
    let mut found = None;
    for _ in 0..60 {
        if !running() {
            return;
        }
        if let Some(session) = get(&lcu, "/lol-gameflow/v1/session").await {
            found = teams(&session, &my_puuid);
            if found.is_some() {
                break;
            }
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    let Some((mut lineup, seen)) = found else {
        return;
    };
    let named = |m: &mut Member, (name, tag): (String, String)| {
        m.opgg = opgg_url(&region, &name, &tag);
        m.name = Some(format!("{name}#{tag}"));
    };
    if let Some(id) = mine.as_ref().and_then(riot_id)
        && let Some(me) = lineup.allies.iter_mut().find(|m| m.me)
    {
        named(me, id);
    }
    show(ordered(lineup.clone()));
    for Seen { ally, index, puuid } in seen {
        if !running() {
            return;
        }
        let profile = get(&lcu, &format!("/lol-summoner/v2/summoners/puuid/{puuid}"))
            .await
            .filter(|s| text(s, "privacy") == "PUBLIC");
        let list = match ally {
            true => &mut lineup.allies,
            false => &mut lineup.enemies,
        };
        if let Some(id) = profile.as_ref().and_then(riot_id)
            && let Some(m) = list.get_mut(index)
        {
            named(m, id);
            show(ordered(lineup.clone()));
        }
    }
    lineup.loading = false;
    show(ordered(lineup));
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const ME: &str = "11111111-1111-1111-1111-111111111111";

    fn player(puuid: &str, champion: i64, position: &str, hidden: bool) -> Value {
        json!({"puuid": puuid, "championId": champion, "selectedPosition": position,
            "nameVisibilityType": if hidden { "HIDDEN" } else { "VISIBLE" }, "summonerName": "nunca lido"})
    }

    fn session(phase: &str) -> Value {
        let p = |n: u8| format!("{n}{n}{n}{n}{n}{n}{n}{n}-2222-2222-2222-222222222222");
        json!({"phase": phase, "gameData": {
            "queue": {"numPlayersPerTeam": 5},
            "teamOne": [player(&p(3), 1, "MIDDLE", false), player(ME, 2, "TOP", false)],
            "teamTwo": [player(&p(4), 3, "", false), player(&p(5), 4, "", true), player(&p(6), 5, "", false)],
            "playerChampionSelections": [{"puuid": p(9), "championId": 99}]
        }})
    }

    #[test]
    fn only_in_game_and_only_who_the_game_shows() {
        assert!(teams(&session("ChampSelect"), ME).is_none());
        assert!(teams(&session("InProgress"), "").is_none());
        let (l, seen) = teams(&session("InProgress"), ME).unwrap();
        let l = ordered(l);
        assert_eq!(
            l.allies.iter().map(|m| m.champion_id).collect::<Vec<_>>(),
            [2, 1]
        );
        assert_eq!(l.allies[0].lane, Some("top"));
        assert!(l.allies[0].me);
        assert_eq!(l.side, Some(Team::Order));
        assert_eq!(
            l.enemies.iter().map(|m| m.champion_id).collect::<Vec<_>>(),
            [3, 4, 5]
        );
        assert_eq!((l.hidden_allies, l.hidden_enemies), (3, 2));
        // Você e o escondido ficam fora da busca; quem só está em playerChampionSelections nem aparece.
        assert_eq!(seen.len(), 3);
        assert!(!seen.iter().any(|s| s.puuid == ME));
        assert!(
            !l.enemies
                .iter()
                .chain(&l.allies)
                .any(|m| m.champion_id == 99)
        );
        assert!(!serde_json::to_string(&l).unwrap().contains("nunca lido"));
    }

    #[test]
    fn opgg_links_are_encoded() {
        assert_eq!(
            opgg_url("BR1", "Nome Com Espaço", "BR1").as_deref(),
            Some("https://op.gg/lol/summoners/br/Nome%20Com%20Espa%C3%A7o-BR1")
        );
        assert_eq!(
            opgg_url("EUW", "a/b?c#d", "x").as_deref(),
            Some("https://op.gg/lol/summoners/euw/a%2Fb%3Fc%23d-x")
        );
        assert!(opgg_url("PBE", "a", "b").is_none());
        assert!(opgg_url("BR", "", "b").is_none());
    }

    #[test]
    fn opgg_match_links() {
        assert_eq!(
            opgg_match_url("BR", "Nome Com Espaço", "BR1", "abc_-x=", 1_796_611_320_000).as_deref(),
            Some(
                "https://op.gg/lol/summoners/br/Nome%20Com%20Espa%C3%A7o-BR1/matches/abc_-x=/1796611320000"
            )
        );
        assert!(opgg_match_url("BR", "a", "b", "../x", 1).is_none());
        assert!(opgg_match_url("BR", "a", "b", "x", 0).is_none());
        assert!(opgg_match_url("", "a", "b", "x", 1).is_none());
    }

    #[test]
    fn names_never_reach_debug() {
        let m = Member {
            name: Some("Alguém#BR1".into()),
            ..Default::default()
        };
        assert!(!format!("{m:?}").contains("Alguém"));
    }
}
