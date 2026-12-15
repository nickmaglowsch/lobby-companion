//! Modo de jogo da sala (Summoner's Rift, ARAM, ARAM: Desordem), lido da sessão do gameflow.
//!
//! Nomes internos da Riot: ARAM = `gameMode` "ARAM" (fila 450); ARAM: Desordem (Mayhem) = "KIWI"
//! (filas 2400, 2401, 2403, 2405, 2410 e as personalizadas 3240 e 3270), os dois no mapa 12. A
//! "Desordem Raiz" ("KIWI_JADE", filas 2450 e 3280) tem outros itens e outras cartas: fica de fora.
//! Filas e nomes conferidos no `queues.json`/`augment-lists.json` de 2026-11-30. No cliente, numa
//! personalizada do Desordem (2026-11-30): fila 3270, `gameMode` "KIWI", mapa 12.

use crate::lcu::Lcu;
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    /// Summoner's Rift (ranqueada, normal…).
    #[default]
    Rift,
    Aram,
    /// ARAM: Desordem (ARAM: Mayhem): o build vem do ARAM e as cartas de `mayhem.rs`.
    Mayhem,
    /// Modo sem dados (Arena, TFT, Desordem Raiz…): o app só mostra, nunca importa.
    Other,
}

/// `gameMode` do ARAM: Desordem (na sessão do gameflow e na API da partida).
pub const MAYHEM_GAME_MODE: &str = "KIWI";
const MAYHEM_QUEUES: &[i64] = &[2400, 2401, 2403, 2405, 2410, 3240, 3270];
const MAYHEM_CLASSIC_QUEUES: &[i64] = &[2450, 3280];
const RIFT_MAP: i64 = 11;
const ARAM_MAP: i64 = 12;

/// Fase do gameflow com a partida começando, em andamento ou sendo reaberta.
pub fn in_game(phase: &str) -> bool {
    matches!(phase, "GameStart" | "InProgress" | "Reconnect")
}

impl Mode {
    /// Os builds deste modo são os do ARAM?
    pub fn is_aram(self) -> bool {
        matches!(self, Mode::Aram | Mode::Mayhem)
    }

    /// Modo da sessão do gameflow (`GET /lol-gameflow/v1/session`). `None` = a sessão não diz o
    /// mapa (sem sala): quem chama mantém o que tinha.
    pub fn from_session(gs: &Value) -> Option<Self> {
        let int = |ptrs: &[&str]| {
            ptrs.iter()
                .find_map(|p| gs.pointer(p).and_then(Value::as_i64).filter(|x| *x > 0))
        };
        let queue = int(&["/gameData/queue/id"]).unwrap_or(0);
        let game_mode = ["/gameData/queue/gameMode", "/map/gameMode"]
            .iter()
            .find_map(|p| {
                gs.pointer(p)
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
            })
            .unwrap_or("");
        if game_mode == "KIWI_JADE" || MAYHEM_CLASSIC_QUEUES.contains(&queue) {
            return Some(Mode::Other);
        }
        if game_mode == MAYHEM_GAME_MODE || MAYHEM_QUEUES.contains(&queue) {
            return Some(Mode::Mayhem);
        }
        if game_mode == "ARAM" {
            return Some(Mode::Aram);
        }
        Some(match int(&["/map/id", "/gameData/queue/mapId"])? {
            RIFT_MAP => Mode::Rift,
            ARAM_MAP => Mode::Aram,
            _ => Mode::Other,
        })
    }

    /// Modo da sala aberta no cliente (só GET). `None` = sem sala ou sem resposta.
    pub async fn of_room(lcu: &Lcu) -> Option<Self> {
        let gs = lcu.get("/lol-gameflow/v1/session").await.ok()?;
        Self::from_session(&gs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn session(id: i64, mode: &str, map: i64) -> Value {
        json!({"map": {"id": map}, "gameData": {"queue": {"id": id, "gameMode": mode, "mapId": map}}})
    }

    #[test]
    fn detects_the_mode_of_the_room() {
        let m = |id, mode, map| Mode::from_session(&session(id, mode, map));
        assert_eq!(m(420, "CLASSIC", 11), Some(Mode::Rift));
        assert_eq!(m(900, "URF", 11), Some(Mode::Rift));
        assert_eq!(m(450, "ARAM", 12), Some(Mode::Aram));
        assert_eq!(m(2400, "KIWI", 12), Some(Mode::Mayhem));
        // só a fila ou só o nome já bastam
        assert_eq!(m(2410, "", 12), Some(Mode::Mayhem));
        assert_eq!(m(0, "KIWI", 0), Some(Mode::Mayhem));
        // Desordem Raiz (itens e cartas próprios), Arena e TFT: sem dados
        assert_eq!(m(2450, "KIWI_JADE", 453), Some(Mode::Other));
        assert_eq!(m(2450, "KIWI", 12), Some(Mode::Other));
        assert_eq!(m(1700, "CHERRY", 30), Some(Mode::Other));
        assert_eq!(m(1100, "TFT", 22), Some(Mode::Other));
        // modo novo no mapa do ARAM: o build do ARAM serve
        assert_eq!(m(9999, "NOVO", 12), Some(Mode::Aram));
        assert_eq!(m(0, "", 0), None);
        assert_eq!(Mode::from_session(&json!({})), None);
    }

    #[test]
    fn game_phases() {
        for p in ["GameStart", "InProgress", "Reconnect"] {
            assert!(in_game(p), "{p}");
        }
        for p in [
            "None",
            "Lobby",
            "ChampSelect",
            "EndOfGame",
            "WaitingForStats",
        ] {
            assert!(!in_game(p), "{p}");
        }
    }

    #[test]
    fn window_names() {
        assert_eq!(serde_json::to_value(Mode::Mayhem).unwrap(), "mayhem");
        assert!(Mode::Mayhem.is_aram() && Mode::Aram.is_aram());
        assert!(!Mode::Rift.is_aram() && !Mode::Other.is_aram());
    }
}
