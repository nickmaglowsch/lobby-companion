//! Timer dos feitiços inimigos, marcado à mão (pedido explícito do usuário em 2026-11-30, sabendo
//! que é zona cinza): com o placar aberto, Alt+clique no feitiço de um inimigo quando você o vê
//! usar. **Desligado por padrão.**
//!
//! - **Nunca ultimate** (a Riot proíbe, mesmo à mão): só os feitiços de [`spell_id`], e só os
//!   ícones de feitiço do placar são áreas de clique.
//! - O app não descobre nada: a contagem começa no seu clique, com a recarga base do cliente (sem
//!   aceleração de feitiços; por isso o `~`). O clique atravessa o overlay e o jogo o recebe igual.
//! - Nada vai para o jogo: com a opção ligada, o texto ("Ahri Flash ~14:32") fica na área de
//!   transferência e quem cola é o jogador. Só campeão e feitiço, nunca nome de jogador.
//! - Só no Summoner's Rift: no ARAM a recarga é outra e as linhas do placar não têm posição.

use crate::assets::Assets;
use crate::hud::{self, Rect};
use crate::live::Player;
use serde::Serialize;

/// Feitiço pelo nome interno da API da partida
/// ("GeneratedTip_SummonerSpell_SummonerFlash_DisplayName"). Por trecho: o nome muda com runas e
/// melhorias ("S12_SummonerTeleportUpgrade", "SummonerFlashPerksHextechFlashtraptionV2"). O Golpear
/// fica de fora (tem cargas).
pub fn spell_id(raw: &str) -> Option<i64> {
    const KNOWN: [(&str, i64); 8] = [
        ("summonerflash", 4),
        ("summonerteleport", 12),
        ("summonerdot", 14),
        ("summonerheal", 7),
        ("summonerexhaust", 3),
        ("summonerhaste", 6),
        ("summonerbarrier", 21),
        ("summonerboost", 1),
    ];
    let raw = raw.to_ascii_lowercase();
    KNOWN
        .iter()
        .find(|(name, _)| raw.contains(name))
        .map(|(_, id)| *id)
}

/// Um feitiço inimigo clicável no placar.
#[derive(Debug, Clone, PartialEq)]
pub struct Slot {
    /// Ícone na área do jogo, em pixels físicos.
    pub icon: Rect,
    pub alias: String,
    pub champion_id: i64,
    pub champion: String,
    pub spell: i64,
    pub name: String,
    pub cooldown: f64,
}

/// Contagem em andamento.
#[derive(Debug, Clone, PartialEq)]
pub struct Timer {
    pub alias: String,
    pub spell: i64,
    /// Relógio do jogo em que o feitiço volta.
    pub ready: f64,
}

/// O que a janela desenha de uma contagem.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct View {
    pub champion_id: i64,
    pub spell: i64,
    pub ready: f64,
    pub seconds: f64,
    /// Centro do ícone no placar.
    pub x: f64,
    pub y: f64,
}

/// Feitiços clicáveis: `enemies` na ordem das linhas do placar. Sem recarga conhecida (cópia antiga
/// dos dados do cliente) ou fora da lista, o ícone não é clicável.
pub fn slots(enemies: &[&Player], assets: &Assets, w: f64, h: f64) -> Vec<Slot> {
    let mut out = Vec::new();
    for (row, p) in enemies.iter().take(5).enumerate() {
        let Some(champ) = assets
            .champions
            .values()
            .find(|c| c.alias.eq_ignore_ascii_case(&p.alias))
        else {
            continue;
        };
        for (slot, raw) in p.spells.iter().enumerate() {
            let Some((id, spell)) =
                spell_id(raw).and_then(|id| Some((id, assets.spells.get(&id)?)))
            else {
                continue;
            };
            if spell.cooldown == 0 {
                continue;
            }
            out.push(Slot {
                icon: hud::scoreboard_enemy_spell(row, slot, w, h),
                alias: p.alias.clone(),
                champion_id: champ.id,
                champion: champ.name.clone(),
                spell: id,
                name: spell.name.clone(),
                cooldown: f64::from(spell.cooldown),
            });
        }
    }
    out
}

/// Feitiço no ponto (x, y) da área do jogo.
pub fn hit(slots: &[Slot], x: f64, y: f64) -> Option<&Slot> {
    slots.iter().find(|s| {
        let r = &s.icon;
        x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h
    })
}

/// Clique num feitiço: começa a contar, ou cancela se já estava contando. Devolve a hora da volta
/// quando começa.
pub fn toggle(timers: &mut Vec<Timer>, slot: &Slot, now: f64) -> Option<f64> {
    prune(timers, now);
    let before = timers.len();
    timers.retain(|t| !(t.spell == slot.spell && t.alias.eq_ignore_ascii_case(&slot.alias)));
    if timers.len() != before {
        return None;
    }
    let ready = now + slot.cooldown;
    timers.push(Timer {
        alias: slot.alias.clone(),
        spell: slot.spell,
        ready,
    });
    Some(ready)
}

/// Tira as que já voltaram.
pub fn prune(timers: &mut Vec<Timer>, now: f64) {
    timers.retain(|t| t.ready > now);
}

/// Contagens em tela, a que volta primeiro na frente. Feitiço trocado no meio da partida (livro de
/// feitiços) não está mais no placar e some.
pub fn views(timers: &[Timer], slots: &[Slot], now: f64) -> Vec<View> {
    let mut out: Vec<View> = timers
        .iter()
        .filter(|t| t.ready > now)
        .filter_map(|t| {
            let s = slots
                .iter()
                .find(|s| s.spell == t.spell && s.alias.eq_ignore_ascii_case(&t.alias))?;
            Some(View {
                champion_id: s.champion_id,
                spell: t.spell,
                ready: t.ready,
                seconds: t.ready - now,
                x: s.icon.x + s.icon.w / 2.0,
                y: s.icon.y + s.icon.h / 2.0,
            })
        })
        .collect();
    out.sort_by(|a, b| a.ready.total_cmp(&b.ready));
    out
}

/// Texto para colar no chat: campeão, feitiço e a hora da volta no relógio do jogo.
pub fn chat_text(slot: &Slot, ready: f64) -> String {
    let s = ready.max(0.0).ceil() as u64;
    format!("{} {} ~{}:{:02}", slot.champion, slot.name, s / 60, s % 60)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::assets::{Champion, Named};
    use crate::live::Team;

    /// Campeões e feitiços inventados com o formato do cliente.
    pub(crate) fn assets() -> Assets {
        let mut a = Assets::default();
        for (id, name, alias) in [(103, "Ahri", "Ahri"), (31, "Cho'Gath", "Chogath")] {
            a.champions.insert(
                id,
                Champion {
                    id,
                    name: name.into(),
                    alias: alias.into(),
                    roles: Vec::new(),
                },
            );
        }
        for (id, name, cooldown) in [
            (4, "Flash", 300),
            (14, "Incendiar", 180),
            (11, "Golpear", 15),
        ] {
            a.spells.insert(
                id,
                Named {
                    name: name.into(),
                    icon: String::new(),
                    categories: Vec::new(),
                    price: 0,
                    from: Vec::new(),
                    special: 0,
                    cooldown,
                },
            );
        }
        a
    }

    fn raw(s: &str) -> String {
        format!("GeneratedTip_SummonerSpell_{s}_DisplayName")
    }

    fn enemy(alias: &str, one: &str, two: &str) -> Player {
        Player {
            alias: alias.into(),
            team: Team::Chaos,
            position: String::new(),
            items: Vec::new(),
            cs: 0,
            kills: 0,
            deaths: 0,
            assists: 0,
            ward_score: 0.0,
            dead: false,
            spells: [raw(one), raw(two)],
            hidden: false,
            level: 1,
        }
    }

    fn board() -> Vec<Slot> {
        let players = [
            enemy("chogath", "SummonerFlash", "SummonerSmite"),
            enemy("Ahri", "SummonerDot", "SummonerFlash"),
        ];
        slots(
            &players.iter().collect::<Vec<_>>(),
            &assets(),
            1920.0,
            1080.0,
        )
    }

    #[test]
    fn only_summoner_spells_are_known() {
        assert_eq!(spell_id(&raw("SummonerFlash")), Some(4));
        assert_eq!(
            spell_id(&raw("SummonerFlashPerksHextechFlashtraptionV2")),
            Some(4)
        );
        assert_eq!(spell_id(&raw("S12_SummonerTeleportUpgrade")), Some(12));
        assert_eq!(spell_id(&raw("SummonerSmite")), None);
        // habilidade de campeão (ultimate) nunca
        assert_eq!(spell_id("GeneratedTip_Spell_AhriR_DisplayName"), None);
        assert_eq!(spell_id(""), None);
    }

    #[test]
    fn click_areas_match_the_scoreboard_layout() {
        let b = board();
        // Golpear fica de fora: 3 clicáveis.
        assert_eq!(
            b.iter()
                .map(|s| (s.alias.as_str(), s.spell))
                .collect::<Vec<_>>(),
            [("chogath", 4), ("Ahri", 14), ("Ahri", 4)]
        );
        // 1920×1080 (k = 0,9): coluna em 960 + (810 − 800) × 0,9; a linha de baixo, 84 × 0,9 depois.
        assert!((b[0].icon.x - 969.0).abs() < 1e-9);
        assert!((b[0].icon.y - (540.0 + (359.0 - 600.0) * 0.9)).abs() < 1e-9);
        assert!((b[1].icon.y - b[0].icon.y - 75.6).abs() < 1e-9);
        assert!((b[2].icon.y - b[1].icon.y - 27.0).abs() < 1e-9);
        let mid = |s: &Slot| (s.icon.x + 12.0, s.icon.y + 12.0);
        for s in &b {
            let (x, y) = mid(s);
            assert_eq!(hit(&b, x, y), Some(s));
        }
        // ícone do Golpear, vão entre os ícones e a coluna do seu time: nada
        let (x, y) = mid(&b[0]);
        assert_eq!(hit(&b, x, y + 27.0), None);
        assert_eq!(hit(&b, x, b[1].icon.y + 26.0), None);
        assert_eq!(hit(&b, 960.0 + (211.0 - 800.0) * 0.9 + 5.0, y), None);
    }

    #[test]
    fn unknown_cooldown_or_champion_is_not_clickable() {
        let mut a = assets();
        a.spells.get_mut(&4).unwrap().cooldown = 0;
        let p = enemy("Ahri", "SummonerFlash", "SummonerDot");
        let other = enemy("NovoCampeao", "SummonerDot", "SummonerDot");
        let b = slots(&[&p, &other], &a, 1920.0, 1080.0);
        assert_eq!(b.iter().map(|s| s.spell).collect::<Vec<_>>(), [14]);
    }

    #[test]
    fn click_starts_and_second_click_cancels() {
        let b = board();
        let mut t = Vec::new();
        assert_eq!(toggle(&mut t, &b[2], 572.0), Some(872.0));
        assert_eq!(toggle(&mut t, &b[1], 580.0), Some(760.0));
        // o que volta antes vem primeiro
        let v = views(&t, &b, 600.0);
        assert_eq!(
            v.iter()
                .map(|v| (v.champion_id, v.spell, v.seconds))
                .collect::<Vec<_>>(),
            [(103, 14, 160.0), (103, 4, 272.0)]
        );
        // o mesmo feitiço de outro campeão é outra contagem; clicar de novo cancela só a dele
        toggle(&mut t, &b[0], 600.0);
        assert_eq!(toggle(&mut t, &b[2], 610.0), None);
        assert_eq!(
            t.iter().map(|t| t.alias.as_str()).collect::<Vec<_>>(),
            ["Ahri", "chogath"]
        );
        // voltou: some, e um clique depois disso começa outra contagem
        assert!(views(&t, &b, 900.0).is_empty());
        assert_eq!(toggle(&mut t, &b[0], 900.0), Some(1200.0));
        assert_eq!(t.len(), 1);
        // feitiço que saiu do placar
        assert!(views(&t, &b[1..], 901.0).is_empty());
    }

    #[test]
    fn chat_text_has_champion_spell_and_clock() {
        let b = board();
        assert_eq!(chat_text(&b[2], 872.0), "Ahri Flash ~14:32");
        assert_eq!(chat_text(&b[0], 604.2), "Cho'Gath Flash ~10:05");
    }
}
