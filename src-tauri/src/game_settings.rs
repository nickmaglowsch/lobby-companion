//! Opção do próprio jogo "mostrar todos os timers no minimapa" (os timers da selva), para ligar
//! pela janela (pedido do usuário em 2026-11-30). O app não guarda cópia: o que aparece é sempre o
//! valor em uso.
//!
//! A chave (`MinimapEnableAllTimers` do `[HUD]`) vai para o `PersistedSettings.json`, sincronizado
//! com o servidor: escrever só no `game.cfg` se perderia. Por isso a troca passa pelo cliente, e só
//! com o jogo fechado (ele regrava as configurações ao sair). Sem o cliente, o valor é o do
//! `game.cfg`, só para mostrar: os dois podem divergir, e com o cliente vale o dele.

use crate::lcu::Lcu;
use serde_json::{Value, json};

pub const PATH: &str = "/lol-game-settings/v1/game-settings";
/// Manda as configurações do cliente para o servidor (sem corpo).
pub const SAVE_PATH: &str = "/lol-game-settings/v1/save";

/// Valor da opção na resposta do cliente. Conferido em 2026-11-30: `HUD.MinimapEnableAllTimers`
/// booleano.
pub fn parse(v: &Value) -> Option<bool> {
    v.pointer("/HUD/MinimapEnableAllTimers")?.as_bool()
}

/// Só esta chave: o resto das configurações do jogador não passa pelo app.
fn patch_body(on: bool) -> Value {
    json!({"HUD": {"MinimapEnableAllTimers": on}})
}

/// Valor em uso no cliente (só GET).
pub async fn read(lcu: &Lcu) -> Option<bool> {
    parse(&lcu.get(PATH).await.ok()?)
}

/// Valor do `game.cfg`, para quando o cliente está fechado.
pub fn read_file() -> Option<bool> {
    let text = std::fs::read_to_string(crate::lcu::game_cfg_path()?).ok()?;
    crate::hud::parse_game_cfg(&text).all_timers
}

/// Troca a opção no cliente e devolve o valor que ficou lá (lido de novo).
pub async fn set(lcu: &Lcu, on: bool) -> Result<bool, String> {
    if crate::overlay::game_running() {
        return Err(crate::t!("jungleTimers.inGame"));
    }
    lcu.patch(PATH, &patch_body(on))
        .await
        .map_err(|e| e.to_string())?;
    lcu.post(SAVE_PATH, &Value::Null)
        .await
        .map_err(|e| e.to_string())?;
    match read(lcu).await {
        Some(now) if now == on => Ok(now),
        _ => Err(crate::t!("jungleTimers.notApplied")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_only_the_client_boolean() {
        let v = json!({"General": {}, "HUD": {"MinimapEnableAllTimers": true, "X": 1}});
        assert_eq!(parse(&v), Some(true));
        let v = json!({"HUD": {"MinimapEnableAllTimers": false}});
        assert_eq!(parse(&v), Some(false));
        // Sem a chave (versão sem a opção): a janela não mostra a caixa.
        assert_eq!(parse(&json!({"HUD": {}})), None);
        assert_eq!(parse(&Value::Null), None);
    }

    #[test]
    fn patch_touches_only_this_key() {
        let body = patch_body(true);
        assert_eq!(body, json!({"HUD": {"MinimapEnableAllTimers": true}}));
        assert_eq!(parse(&body), Some(true));
        assert!(crate::lcu::write_allowed("PATCH", PATH));
        assert!(crate::lcu::write_allowed("POST", SAVE_PATH));
        // Nada além desses dois.
        assert!(!crate::lcu::write_allowed("PUT", PATH));
        assert!(!crate::lcu::write_allowed(
            "PATCH",
            "/lol-game-settings/v1/input-settings"
        ));
    }
}
