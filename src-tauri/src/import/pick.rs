//! Pré-seleção no clique: o jogador clica numa sugestão de pick e o app **marca** esse campeão no
//! cliente, como um clique no retrato dele. **Nunca trava**: o corpo só leva o `championId`, e
//! travar continua com o jogador, no cliente. Nada sai sozinho.
//!
//! A sessão é lida de novo na hora do clique: só vale a ação de escolha do próprio
//! `localPlayerCellId` que ainda não foi concluída, e nunca um campeão banido, escolhido ou
//! declarado por outro.

use crate::champselect;
use crate::lcu::Lcu;
use serde_json::{Value, json};

/// Caminho e corpo do PATCH que marca o campeão, ou o motivo para não marcar.
pub fn pick_request(session: &Value, champion_id: i64) -> Result<(String, Value), String> {
    if champion_id <= 0 {
        return Err(crate::t!("ban.invalid"));
    }
    let action = champselect::my_pick_action(session).ok_or_else(|| crate::t!("pick.notNow"))?;
    let draft = champselect::parse_draft(session).unwrap_or_default();
    // `taken` não traz o seu próprio declarado (marcar de novo pode), mas traz banido, do inimigo e
    // de aliado, mesmo que seja o que você declarou.
    if draft.taken.contains(&champion_id) {
        return Err(crate::t!("ban.unavailable"));
    }
    Ok((
        format!("/lol-champ-select/v1/session/actions/{action}"),
        json!({"championId": champion_id}),
    ))
}

pub async fn apply(lcu: &Lcu, champion_id: i64) -> Result<(), String> {
    let session = lcu
        .get("/lol-champ-select/v1/session")
        .await
        .map_err(|_| crate::t!("ban.notInSelect"))?;
    let (path, body) = pick_request(&session, champion_id)?;
    lcu.patch(&path, &body).await.map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Você (célula 2) já declarou o 31; um aliado declarou o 99; o inimigo pegou o 64; 238 banido.
    fn session() -> Value {
        json!({
            "localPlayerCellId": 2,
            "myTeam": [
                {"cellId": 1, "championId": 0, "championPickIntent": 99},
                {"cellId": 2, "championId": 0, "championPickIntent": 31}
            ],
            "theirTeam": [{"cellId": 6, "championId": 64}],
            "bans": {"myTeamBans": [], "theirTeamBans": [238]},
            "actions": [[
                {"id": 8, "actorCellId": 2, "type": "ban", "isInProgress": true, "completed": false, "championId": 0}
            ], [
                {"id": 11, "actorCellId": 1, "type": "pick", "isInProgress": true, "completed": false, "championId": 0},
                {"id": 12, "actorCellId": 2, "type": "pick", "isInProgress": false, "completed": false, "championId": 0}
            ]]
        })
    }

    #[test]
    fn marks_the_champion_and_never_locks() {
        for in_progress in [true, false] {
            let mut s = session();
            s["actions"][1][1]["isInProgress"] = json!(in_progress);
            let (path, body) = pick_request(&s, 234).unwrap();
            assert_eq!(path, "/lol-champ-select/v1/session/actions/12");
            // Só o campeão: com `completed` o cliente travaria.
            assert_eq!(body, json!({"championId": 234}));
            assert!(crate::lcu::write_allowed("PATCH", &path));
        }
    }

    #[test]
    fn only_my_open_pick() {
        // já travou
        let mut s = session();
        s["actions"][1][1]["completed"] = json!(true);
        assert!(pick_request(&s, 234).is_err());
        // a ação de ban nunca entra, nem a escolha de outro jogador
        let mut s = session();
        s["actions"][1][1]["type"] = json!("ban");
        assert!(pick_request(&s, 234).is_err());
        let mut s = session();
        s["actions"][1][1]["actorCellId"] = json!(3);
        assert!(pick_request(&s, 234).is_err());
        assert!(pick_request(&json!({}), 234).is_err());
    }

    #[test]
    fn refuses_what_others_have() {
        assert!(pick_request(&session(), 238).is_err(), "banido");
        assert!(
            pick_request(&session(), 99).is_err(),
            "declarado por aliado"
        );
        assert!(pick_request(&session(), 64).is_err(), "do inimigo");
        assert!(pick_request(&session(), 0).is_err());
        assert!(pick_request(&session(), 31).is_ok(), "o que você já marcou");
    }

    #[test]
    fn my_declared_champion_once_taken() {
        // o inimigo pegou o seu declarado
        let mut s = session();
        s["theirTeam"] = json!([{"cellId": 6, "championId": 31}]);
        assert!(pick_request(&s, 31).is_err(), "escolhido pelo inimigo");
        // alguém baniu o seu declarado
        let mut s = session();
        s["bans"]["theirTeamBans"] = json!([31]);
        assert!(pick_request(&s, 31).is_err(), "banido");
        let mut s = session();
        s["bans"]["myTeamBans"] = json!([31]);
        assert!(pick_request(&s, 31).is_err(), "banido pelo seu time");
        // ban concluído nas ações (antes de aparecer em `bans`)
        let mut s = session();
        s["actions"][0][0]["completed"] = json!(true);
        s["actions"][0][0]["championId"] = json!(31);
        assert!(pick_request(&s, 31).is_err(), "o seu próprio ban");
        // livre: continua valendo
        let (path, body) = pick_request(&session(), 31).unwrap();
        assert_eq!(path, "/lol-champ-select/v1/session/actions/12");
        assert_eq!(body, json!({"championId": 31}));
    }
}
