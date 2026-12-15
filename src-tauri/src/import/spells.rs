//! Feitiços de invocador: aplica a dupla mais jogada mantendo cada feitiço na tecla em que já está
//! (o Flash não troca de D para F).

use crate::champselect::Me;
use crate::lcu::Lcu;
use crate::lola::model::Build;
use serde_json::json;

pub const FLASH: i64 = 4;

/// `rec` = recomendação; `cur` = (D, F) atuais; `flash_slot` = 1 (D) ou 2 (F) quando não dá para deduzir.
pub fn arrange(rec: (i64, i64), cur: (i64, i64), flash_slot: u8) -> (i64, i64) {
    let r = [rec.0, rec.1];
    let mut out = [0i64; 2];
    if r.contains(&cur.0) {
        out[0] = cur.0;
    }
    if r.contains(&cur.1) && cur.1 != out[0] {
        out[1] = cur.1;
    }
    if out == [0, 0] && r.contains(&FLASH) {
        out[usize::from(flash_slot == 2)] = FLASH;
    }
    let rest: Vec<i64> = r.into_iter().filter(|x| !out.contains(x)).collect();
    let mut rest = rest.into_iter();
    // Recomendação repetida ("4_4"): a tecla que sobra fica como está (antes, `remove(0)`
    // numa lista vazia derrubava o app).
    for (slot, keep) in out.iter_mut().zip([cur.0, cur.1]) {
        if *slot == 0 {
            *slot = rest.next().unwrap_or(keep);
        }
    }
    (out[0], out[1])
}

/// A dupla mais jogada do build (ids do lolalytics).
pub fn recommended(build: &Build) -> Vec<i64> {
    build
        .spells
        .first()
        .map(|c| c.ids.iter().filter_map(|s| s.parse().ok()).collect())
        .unwrap_or_default()
}

/// O que a importação faz com os feitiços.
#[derive(Debug, PartialEq)]
pub enum SpellStep {
    /// O build não traz uma dupla.
    Missing,
    /// Você já está com a dupla do build.
    Already,
    /// Mandar esta dupla (D, F).
    Apply((i64, i64)),
}

/// Feitiços só existem na seleção (`me` = você na sessão, `None` fora dela) e só valem para o
/// campeão do próprio jogador: `None` = nada a fazer. `rec` = a dupla do build ([`recommended`]).
pub fn choose(rec: &[i64], me: Option<&Me>, champion_id: i64, flash_slot: u8) -> Option<SpellStep> {
    let me = me.filter(|m| m.current_champion() == champion_id)?;
    let &[a, b] = rec else {
        return Some(SpellStep::Missing);
    };
    let pair = arrange((a, b), (me.spell1, me.spell2), flash_slot);
    Some(if pair == (me.spell1, me.spell2) {
        SpellStep::Already
    } else {
        SpellStep::Apply(pair)
    })
}

pub async fn apply(lcu: &Lcu, pair: (i64, i64)) -> Result<String, String> {
    lcu.patch(
        "/lol-champ-select/v1/session/my-selection",
        &json!({"spell1Id": pair.0, "spell2Id": pair.1}),
    )
    .await?;
    Ok(crate::t!("import.spellsApplied"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_keys() {
        // recomendação Flash+Smite, usuário tem Flash no F → Smite no D
        assert_eq!(arrange((4, 11), (14, 4), 1), (11, 4));
        // usuário já tem Flash no D
        assert_eq!(arrange((4, 11), (4, 12), 2), (4, 11));
        // nada em comum: usa a preferência do Flash
        assert_eq!(arrange((4, 11), (3, 7), 2), (11, 4));
        assert_eq!(arrange((4, 11), (3, 7), 1), (4, 11));
        // sem Flash na recomendação
        assert_eq!(arrange((6, 11), (3, 7), 1), (6, 11));
        // já igual
        assert_eq!(arrange((4, 11), (11, 4), 1), (11, 4));
        // recomendação repetida não derruba o app
        assert_eq!(arrange((4, 4), (4, 7), 1), (4, 7));
        assert_eq!(arrange((4, 4), (3, 7), 2), (3, 4));
    }

    #[test]
    fn spells_only_for_your_champion_in_the_selection() {
        let me = Me {
            champion_id: 31,
            hover_id: 0,
            position: None,
            spell1: 14,
            spell2: 11,
            locked: true,
        };
        // Fora da seleção, ou com a janela em outro campeão: nada.
        assert_eq!(choose(&[4, 11], None, 31, 1), None);
        assert_eq!(choose(&[4, 11], Some(&me), 62, 1), None);
        // O build sem uma dupla.
        assert_eq!(choose(&[4], Some(&me), 31, 1), Some(SpellStep::Missing));
        assert_eq!(choose(&[], Some(&me), 31, 1), Some(SpellStep::Missing));
        // A Smite fica onde está.
        assert_eq!(
            choose(&[4, 11], Some(&me), 31, 1),
            Some(SpellStep::Apply((4, 11)))
        );
        assert_eq!(
            choose(&[14, 11], Some(&me), 31, 1),
            Some(SpellStep::Already)
        );
        // Antes de travar vale o campeão em destaque.
        let hover = Me {
            champion_id: 0,
            hover_id: 62,
            ..me
        };
        assert_eq!(
            choose(&[14, 11], Some(&hover), 62, 1),
            Some(SpellStep::Already)
        );
    }
}
