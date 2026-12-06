//! Item contra a composição inimiga, na partida (pedido do usuário em 2026-12-06): corte de cura
//! quando os inimigos compraram roubo de vida ou vampirismo, e armadura ou resistência mágica quando
//! o dano deles é quase todo de um tipo. Só pelos itens que o placar mostra a todos (`items` da API
//! da partida) e pelas categorias do `items.json` do cliente; nada que o jogo esconda.
//!
//! É sugestão: aparece junto do lembrete do próximo item, quando o ouro dá ou com a tecla do placar.
//! Os itens sugeridos são componentes baratos de cada caminho (o jogador escolhe o item final), e
//! um id que o patch tirou da loja some sozinho (só vale o que está no `items.json`).

use crate::assets::Assets;
use crate::fit::Style;
use crate::live::{Game, Player};
use serde::Serialize;

/// Itens que dão Feridas Dolorosas (corte de cura). Ids estáveis há anos; só valem os que existem
/// no `items.json` do patch.
pub const ANTIHEAL: [i64; 8] = [3123, 3033, 6609, 3916, 3165, 3011, 3076, 3075];
/// Inimigos com pelo menos tantos itens de cura (roubo de vida, vampirismo): corte de cura.
pub const HEAL_ITEMS: usize = 2;
/// Item de cura que conta (o Cetro Vampírico conta; iniciais como a Lâmina de Doran, não).
const HEAL_MIN_PRICE: u32 = 900;
/// Ouro em itens de dano dos inimigos a partir do qual o tipo de dano diz alguma coisa.
pub const DAMAGE_MIN_GOLD: f64 = 4000.0;
/// Parte do dano (em ouro de itens) de um tipo só a partir da qual vale a defesa dele.
pub const DAMAGE_SHARE: f64 = 0.65;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Counter {
    /// "antiheal", "armor" ou "magicResist".
    pub kind: String,
    pub item: i64,
    /// Ouro que falta (componentes que você tem descontados).
    pub cost: u32,
    /// O ouro da mochila já dá: a janela mostra sem a tecla do placar.
    pub ready: bool,
    /// Itens de cura dos inimigos ("antiheal") ou a parte do dano do tipo (0..1).
    pub amount: f64,
}

/// Defesa contra um tipo de dano: o que já defende e o que sugerir (sem e com bota completa).
struct Defense {
    kind: &'static str,
    categories: &'static [&'static str],
    without_boots: &'static [i64],
    with_boots: &'static [i64],
}

/// Botas de armadura ou de resistência, senão a Cota de Malha ou a Capa da Anulação (e os
/// componentes menores, se o patch tirar esses).
const DEFENSES: [Defense; 2] = [
    Defense {
        kind: "armor",
        categories: &["Armor"],
        without_boots: &[3047, 1031, 1029],
        with_boots: &[1031, 1029],
    },
    Defense {
        kind: "magicResist",
        categories: &["SpellBlock", "MagicResist"],
        without_boots: &[3111, 1057, 1033],
        with_boots: &[1057, 1033],
    },
];

fn price(id: i64, assets: &Assets) -> u32 {
    assets.items.get(&id).map_or(0, |i| i.price)
}

/// O primeiro da lista que existe no patch.
fn first_known(ids: &[i64], assets: &Assets) -> Option<i64> {
    ids.iter().copied().find(|id| price(*id, assets) > 0)
}

/// Corte de cura que combina com a sua build.
fn antiheal_for(style: Option<Style>, ap_build: bool, assets: &Assets) -> Option<i64> {
    let ids: &[i64] = match style {
        Some(Style::Tank) => &[3076, 3075],
        Some(Style::Enchanter) => &[3011, 3916],
        Some(Style::Ap) => &[3916, 3165],
        Some(Style::Ad | Style::Attack) => &[3123, 3033, 6609],
        None if ap_build => &[3916, 3165],
        None => &[3123, 3033, 6609],
    };
    first_known(ids, assets)
}

/// Ouro em itens de dano físico e mágico (um item dos dois tipos conta metade em cada).
pub fn damage_gold(players: &[&Player], assets: &Assets) -> (f64, f64) {
    let (mut ad, mut ap) = (0.0, 0.0);
    for (id, count) in players.iter().flat_map(|p| &p.items) {
        let has = |c: &str| assets.item_has(*id, c);
        if has("Consumable") || has("Trinket") {
            continue;
        }
        let gold = f64::from(price(*id, assets)) * f64::from((*count).max(1));
        let physical = has("Damage") || has("CriticalStrike") || has("AttackSpeed");
        match (physical, has("SpellDamage")) {
            (true, true) => {
                ad += gold / 2.0;
                ap += gold / 2.0;
            }
            (true, false) => ad += gold,
            (false, true) => ap += gold,
            _ => {}
        }
    }
    (ad, ap)
}

/// O que comprar contra o time inimigo, do mais urgente ao menos (no máximo um de cada tipo).
pub fn counters(game: &Game, me: &Player, style: Option<Style>, assets: &Assets) -> Vec<Counter> {
    let enemies: Vec<&Player> = game.players.iter().filter(|p| p.team != me.team).collect();
    let owned: Vec<i64> = me.items.iter().map(|(id, _)| *id).collect();
    let roots: Vec<i64> = owned.iter().map(|id| assets.item_root(*id)).collect();
    let has_any = |test: &dyn Fn(i64) -> bool| owned.iter().chain(&roots).any(|id| test(*id));
    let cost = |id: i64| crate::overlay::remaining_cost(id, &owned, assets);
    let mut out = Vec::new();

    let heal_items = enemies
        .iter()
        .flat_map(|p| &p.items)
        .filter(|(id, _)| {
            (assets.item_has(*id, "LifeSteal") || assets.item_has(*id, "SpellVamp"))
                && price(*id, assets) >= HEAL_MIN_PRICE
        })
        .count();
    if heal_items >= HEAL_ITEMS && !has_any(&|id| ANTIHEAL.contains(&id)) {
        let (my_ad, my_ap) = damage_gold(&[me], assets);
        if let Some(item) = antiheal_for(style, my_ap > my_ad, assets) {
            out.push(Counter {
                kind: "antiheal".into(),
                item,
                cost: cost(item),
                ready: game.gold >= f64::from(cost(item)),
                amount: heal_items as f64,
            });
        }
    }

    let (ad, ap) = damage_gold(&enemies, assets);
    if ad + ap >= DAMAGE_MIN_GOLD {
        let boots = has_any(&|id| assets.is_finished_boots(id));
        for d in DEFENSES {
            let share = if d.kind == "armor" { ad } else { ap } / (ad + ap);
            if share < DAMAGE_SHARE
                || has_any(&|id| d.categories.iter().any(|c| assets.item_has(id, c)))
            {
                continue;
            }
            let (kind, without_boots, with_boots) = (d.kind, d.without_boots, d.with_boots);
            let list = if boots { with_boots } else { without_boots };
            if let Some(item) = first_known(list, assets) {
                out.push(Counter {
                    kind: kind.into(),
                    item,
                    cost: cost(item),
                    ready: game.gold >= f64::from(cost(item)),
                    amount: share,
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::Named;
    use crate::live::Team;

    fn item(price: u32, cats: &[&str], from: &[i64]) -> Named {
        Named {
            name: String::new(),
            icon: String::new(),
            categories: cats.iter().map(ToString::to_string).collect(),
            price,
            from: from.to_vec(),
            special: 0,
            cooldown: 0,
        }
    }

    /// Números do formato do `items.json`; preços aproximados.
    fn assets() -> Assets {
        let mut a = Assets::default();
        for (id, n) in [
            (1036, item(350, &["Damage"], &[])),
            (
                3153,
                item(3200, &["Damage", "AttackSpeed", "LifeSteal"], &[]),
            ),
            (3072, item(3400, &["Damage", "LifeSteal"], &[])),
            (1053, item(900, &["Damage", "LifeSteal"], &[])),
            (1055, item(450, &["Damage", "LifeSteal", "Lane"], &[])),
            (3089, item(3600, &["SpellDamage"], &[])),
            (3157, item(3250, &["SpellDamage", "Armor"], &[])),
            (3123, item(800, &["Damage"], &[1036])),
            (3916, item(800, &["SpellDamage"], &[])),
            (3076, item(800, &["Armor"], &[])),
            (3047, item(1200, &["Armor", "Boots"], &[1001])),
            (3111, item(1250, &["SpellBlock", "Boots"], &[1001])),
            (1001, item(300, &["Boots"], &[])),
            (1031, item(800, &["Armor"], &[])),
            (1057, item(900, &["SpellBlock"], &[])),
            (2003, item(50, &["Consumable"], &[])),
        ] {
            a.items.insert(id, n);
        }
        a
    }

    fn player(team: Team, items: &[i64]) -> Player {
        Player {
            alias: "X".into(),
            team,
            position: String::new(),
            items: items.iter().map(|id| (*id, 1)).collect(),
            cs: 0,
            kills: 0,
            deaths: 0,
            assists: 0,
            ward_score: 0.0,
            dead: false,
            spells: Default::default(),
            hidden: false,
            level: 1,
        }
    }

    fn game(players: Vec<Player>) -> Game {
        Game {
            time: 900.0,
            map: 11,
            mode: "CLASSIC".into(),
            gold: 0.0,
            health: None,
            ability_ids: Vec::new(),
            abilities: None,
            level: None,
            players,
            events: Vec::new(),
        }
    }

    #[test]
    fn antiheal_when_enemies_buy_healing_and_you_have_none() {
        let a = assets();
        let me = player(Team::Order, &[1036]);
        let g = game(vec![
            me.clone(),
            player(Team::Chaos, &[3153, 2003]),
            player(Team::Chaos, &[1053, 1055]),
        ]);
        let c = counters(&g, &me, Some(Style::Ad), &a);
        assert_eq!(c[0].kind, "antiheal");
        assert_eq!(c[0].item, 3123);
        // O componente que você tem sai do custo.
        assert_eq!(c[0].cost, 450);
        // Sem ouro na mochila (o `game()` do teste tem 0): só com a tecla do placar.
        assert!(!c[0].ready);
        assert_eq!(c[0].amount, 2.0);
        // De AP, a Orbe; tanque, a Armadura de Espinhos.
        assert_eq!(counters(&g, &me, Some(Style::Ap), &a)[0].item, 3916);
        assert_eq!(counters(&g, &me, Some(Style::Tank), &a)[0].item, 3076);
        // Sem estilo, pelo que você comprou.
        let mage = player(Team::Order, &[3089]);
        assert_eq!(counters(&g, &mage, None, &a)[0].item, 3916);
        // Já tem corte de cura: nada.
        let cut = player(Team::Order, &[3123]);
        let only_armor = counters(&g, &cut, Some(Style::Ad), &a);
        assert!(only_armor.iter().all(|c| c.kind != "antiheal"));
        // Só um item de cura (a Lâmina de Doran não conta): nada.
        let g = game(vec![
            me.clone(),
            player(Team::Chaos, &[3153]),
            player(Team::Chaos, &[1055]),
        ]);
        assert!(counters(&g, &me, Some(Style::Ad), &a).is_empty());
    }

    #[test]
    fn defense_when_enemy_damage_is_mostly_one_type() {
        let a = assets();
        let me = player(Team::Order, &[]);
        // 3600 + 3600 de AP contra 350 de AD: resistência mágica, com a bota se você não tem.
        let g = game(vec![
            me.clone(),
            player(Team::Chaos, &[3089]),
            player(Team::Chaos, &[3089, 1036]),
        ]);
        let c = counters(&g, &me, None, &a);
        assert_eq!(c.len(), 1);
        assert_eq!((c[0].kind.as_str(), c[0].item), ("magicResist", 3111));
        assert!(c[0].amount > 0.9);
        // Com bota completa: a Capa da Anulação.
        let booted = player(Team::Order, &[3047]);
        assert_eq!(counters(&g, &booted, None, &a)[0].item, 1057);
        // Já tem resistência mágica: nada.
        let mr = player(Team::Order, &[3111]);
        assert!(counters(&g, &mr, None, &a).is_empty());
        // Pouco ouro em dano ainda: nada.
        let g = game(vec![me.clone(), player(Team::Chaos, &[3089])]);
        assert!(counters(&g, &me, None, &a).is_empty());
        // Misturado: nada.
        let g = game(vec![
            me.clone(),
            player(Team::Chaos, &[3089]),
            player(Team::Chaos, &[3072]),
        ]);
        assert!(counters(&g, &me, None, &a).is_empty());
        // Dano físico: botas de armadura.
        let g = game(vec![
            me.clone(),
            player(Team::Chaos, &[3072]),
            player(Team::Chaos, &[3072]),
        ]);
        let c = counters(&g, &me, None, &a);
        assert_eq!(c.last().map(|c| c.item), Some(3047));
    }

    #[test]
    fn items_out_of_the_patch_are_never_suggested() {
        let mut a = assets();
        a.items.remove(&3123);
        a.items.remove(&3033);
        a.items.remove(&6609);
        let me = player(Team::Order, &[]);
        let g = game(vec![
            me.clone(),
            player(Team::Chaos, &[3153]),
            player(Team::Chaos, &[3153]),
        ]);
        assert!(
            counters(&g, &me, Some(Style::Ad), &a)
                .iter()
                .all(|c| c.kind != "antiheal")
        );
    }
}
