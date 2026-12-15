//! Contas da loja do jogo: ouro em itens, quanto falta para um item descontando os componentes que
//! você tem e o próximo item do build quando o ouro dá (o lembrete do overlay).

use crate::assets::Assets;
use crate::live::Player;
use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NextItem {
    /// Próximo item do build.
    pub id: i64,
    /// Ouro que falta para o que aparece: o item, ou o componente (`part`) quando o item todo
    /// ainda não dá (componentes que você tem já descontados).
    pub cost: u32,
    /// Componente do item que o ouro já compra (o mais caro), quando o item todo não dá.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<i64>,
}

/// Preço total do item (0 = fora do `items.json` do patch).
pub fn price(id: i64, assets: &Assets) -> u32 {
    assets.items.get(&id).map_or(0, |i| i.price)
}

/// Ouro em itens: preço total de cada item (sem consumíveis e berloques).
pub fn items_value(items: &[(i64, u32)], assets: &Assets) -> u32 {
    items
        .iter()
        .filter(|(id, _)| !assets.item_has(*id, "Consumable") && !assets.item_has(*id, "Trinket"))
        .map(|(id, _)| price(*id, assets))
        .sum()
}

/// Ouro que falta para `id` descontando os componentes em `owned` (cada um usado uma vez). O
/// próprio item não conta como componente dele: só as partes são procuradas em `owned`.
fn cost_without(id: i64, owned: &mut Vec<i64>, assets: &Assets, depth: u8) -> u32 {
    let Some(item) = assets.items.get(&id) else {
        return 0;
    };
    if depth > 6 || item.from.is_empty() {
        return item.price;
    }
    let combine = item
        .price
        .saturating_sub(item.from.iter().map(|c| price(*c, assets)).sum());
    combine
        + item
            .from
            .iter()
            .map(|&c| match owned.iter().position(|x| *x == c) {
                Some(pos) => {
                    owned.swap_remove(pos);
                    0
                }
                None => cost_without(c, owned, assets, depth + 1),
            })
            .sum::<u32>()
}

/// Ouro que falta para `target` descontando os componentes que você tem (cada um usado uma vez).
pub fn remaining_cost(target: i64, owned: &[i64], assets: &Assets) -> u32 {
    cost_without(target, &mut owned.to_vec(), assets, 0)
}

/// Componentes de `id` que faltam, com o ouro que falta para cada um: a mesma conta do
/// `cost_without` (cada componente que você tem desconta uma vez só), anotando no caminho cada
/// parte que não está na mochila (inclusive as de dentro de outra parte).
fn missing_parts(id: i64, owned: &mut Vec<i64>, assets: &Assets, depth: u8) -> Vec<(i64, u32)> {
    let mut out = Vec::new();
    let Some(item) = assets.items.get(&id) else {
        return out;
    };
    if depth > 6 {
        return out;
    }
    for &c in &item.from {
        match owned.iter().position(|x| *x == c) {
            Some(pos) => {
                owned.swap_remove(pos);
            }
            None => {
                // As partes da parte primeiro: o que você tem dela já sai do preço dela.
                let before = owned.clone();
                let inner = missing_parts(c, owned, assets, depth + 1);
                let cost = cost_without(c, &mut before.clone(), assets, depth + 1);
                out.extend(inner);
                out.push((c, cost));
            }
        }
    }
    out
}

/// Inventário cheio: as 6 casas de item ocupadas (o berloque tem a casa dele). Cada entrada da
/// lista da API ocupa uma casa (poções empilhadas são uma entrada só).
fn bag_full(me: &Player, assets: &Assets) -> bool {
    me.items
        .iter()
        .filter(|(id, _)| !assets.item_has(*id, "Trinket"))
        .count()
        >= 6
}

/// Próximo item do build que você ainda não tem, quando o ouro da mochila dá. Se o item todo ainda
/// não dá, o componente mais caro dele que o ouro compra (os que você tem não contam de novo); se
/// nenhum dá, nada. Item que não se compra (upgrade de missão ou que vem sozinho,
/// `Assets::item_root`) conta como o item de onde sai: com o World Atlas, o Bloodsong do build já
/// está a caminho; sem ele, o lembrete é o Atlas. O componente só depois do primeiro item (antes
/// disso o que se compra é o início, que não está no caminho do build) e, com as 6 casas cheias, só
/// o que junta algo da mochila. O item inteiro aparece mesmo com a mochila cheia, como sempre foi:
/// a API pode listar itens que não ocupam casa (não conferido numa partida).
pub fn next_item(path: &[i64], me: &Player, gold: f64, assets: &Assets) -> Option<NextItem> {
    let owned: Vec<i64> = me.items.iter().map(|(id, _)| *id).collect();
    let roots: Vec<i64> = owned.iter().map(|id| assets.item_root(*id)).collect();
    // Só cabe uma bota: com qualquer uma completa na mochila (mesmo outra que não a do build), as
    // botas do build saem do lembrete. Com a simples, a completa continua nele.
    let has_boots = owned.iter().any(|id| assets.is_finished_boots(*id));
    let (target, cost) = path
        .iter()
        .map(|id| assets.item_root(*id))
        .filter(|root| !roots.contains(root))
        .filter(|root| !(has_boots && assets.item_has(*root, "Boots")))
        // Custo zero (item fora do `items.json`): pula em vez de travar o lembrete.
        .map(|root| (root, cost_without(root, &mut owned.clone(), assets, 0)))
        .find(|(_, cost)| *cost > 0)?;
    if gold >= f64::from(cost) {
        return Some(NextItem {
            id: target,
            cost,
            part: None,
        });
    }
    // Na fonte, só com o berloque e consumíveis: o ouro é do item de início, não de um componente.
    let started = me
        .items
        .iter()
        .any(|(id, _)| !assets.item_has(*id, "Trinket") && !assets.item_has(*id, "Consumable"));
    if !started {
        return None;
    }
    let full = bag_full(me, assets);
    // Com a mochila cheia, só cabe o componente que gasta algo dela (custa menos que o preço cheio).
    let fits = |id: i64, cost: u32| !full || cost < price(id, assets);
    // O item todo não dá: o componente mais caro que dá (pelo preço cheio, que é o quanto ele
    // adianta o item; empate, o que falta menos).
    let (part, cost) = missing_parts(target, &mut owned.clone(), assets, 0)
        .into_iter()
        .filter(|(id, cost)| *cost > 0 && gold >= f64::from(*cost) && fits(*id, *cost))
        .max_by_key(|(id, cost)| (price(*id, assets), std::cmp::Reverse(*cost)))?;
    Some(NextItem {
        id: target,
        cost,
        part: Some(part),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::live::Team;
    use crate::overlay::tests::{assets, item, player};

    #[test]
    fn remaining_cost_discounts_owned_components() {
        let a = assets();
        assert_eq!(remaining_cost(3071, &[], &a), 3000);
        // Com o martelo: falta a receita (1025) + a picareta (875).
        assert_eq!(remaining_cost(3071, &[3133], &a), 1900);
        // Com uma espada longa: 3000 − 350.
        assert_eq!(remaining_cost(3071, &[1036], &a), 2650);
        // Duas espadas e a picareta: 1025 + 400.
        assert_eq!(remaining_cost(3071, &[1036, 1036, 1037], &a), 1425);
        // Item sem componentes: o preço cheio.
        assert_eq!(remaining_cost(1037, &[1037], &a), 875);
    }

    #[test]
    fn next_item_only_when_gold_is_enough() {
        let a = assets();
        let me = player("Chogath", Team::Order, "JUNGLE", &[1001, 3133], 80);
        let path = [1001, 3071, 1037];
        // Botas já tem; o próximo é o 3071, faltando 1900. Sem ouro para ele, a picareta que
        // falta (`next_item_suggests_best_affordable_component`); sem ouro nem para ela, nada.
        assert_eq!(next_item(&path, &me, 874.0, &a), None);
        assert_eq!(
            next_item(&path, &me, 1899.0, &a).and_then(|n| n.part),
            Some(1037)
        );
        assert_eq!(
            next_item(&path, &me, 1900.0, &a),
            Some(NextItem {
                id: 3071,
                cost: 1900,
                part: None,
            })
        );
        // Build completo: nada.
        let done = player("Chogath", Team::Order, "JUNGLE", &[1001, 3071, 1037], 80);
        assert_eq!(next_item(&path, &done, 9999.0, &a), None);
    }

    /// O retorno comum (1.100 a 1.500 de ouro) contra um item de 3.000: o componente mais caro que
    /// o ouro compra, com o item do build junto.
    #[test]
    fn no_component_before_the_first_item() {
        let a = assets();
        // Na fonte: mochila vazia, ou só berloque e poção. O ouro é do item de início.
        for bag in [&[][..], &[3340, 2003][..]] {
            let me = player("Chogath", Team::Order, "TOP", bag, 0);
            assert_eq!(next_item(&[3071], &me, 500.0, &a), None);
            // O item inteiro continua aparecendo se o ouro der.
            assert!(next_item(&[3071], &me, 3000.0, &a).is_some());
        }
        // Com o primeiro item comprado, o componente aparece.
        let me = player("Chogath", Team::Order, "TOP", &[1001, 3340], 0);
        assert_eq!(
            next_item(&[3071], &me, 500.0, &a).map(|n| n.part),
            Some(Some(1036))
        );
    }

    #[test]
    fn next_item_suggests_best_affordable_component() {
        let a = assets();
        // Já com um item (as botas simples não entram no 3071): o componente vale.
        let me = player("Chogath", Team::Order, "TOP", &[1001], 0);
        let next = |gold: f64| next_item(&[3071], &me, gold, &a).map(|n| (n.id, n.part, n.cost));
        // Martelo (1.100) é a parte mais cara que dá.
        assert_eq!(next(1300.0), Some((3071, Some(3133), 1100)));
        // Sem o martelo: a picareta (875) vence a espada longa de dentro do martelo.
        assert_eq!(next(900.0), Some((3071, Some(1037), 875)));
        // Só a espada longa (parte da parte) cabe.
        assert_eq!(next(400.0), Some((3071, Some(1036), 350)));
        // O item todo dá: ele, sem parte.
        assert_eq!(next(3000.0), Some((3071, None, 3000)));
        // Com uma espada longa, o martelo custa 750: dá com 800 e vence a picareta.
        let me = player("Chogath", Team::Order, "TOP", &[1036], 0);
        assert_eq!(
            next_item(&[3071], &me, 800.0, &a).map(|n| (n.part, n.cost)),
            Some((Some(3133), 750))
        );
    }

    #[test]
    fn owned_component_counted_once() {
        let a = assets();
        // Uma espada longa na mochila e o martelo pede duas: a segunda continua faltando.
        let me = player("Chogath", Team::Order, "TOP", &[1036], 0);
        assert_eq!(
            next_item(&[3071], &me, 400.0, &a).map(|n| (n.part, n.cost)),
            Some((Some(1036), 350))
        );
        // Com o martelo, as espadas de dentro dele não aparecem; falta só a picareta.
        let me = player("Chogath", Team::Order, "TOP", &[3133], 0);
        let parts = missing_parts(3071, &mut vec![3133], &a, 0);
        assert_eq!(parts, vec![(1037, 875)]);
        assert_eq!(
            next_item(&[3071], &me, 1000.0, &a).map(|n| n.part),
            Some(Some(1037))
        );
        // Duas espadas: o martelo sai pela receita (400), e nenhuma espada é sugerida de novo.
        let parts = missing_parts(3071, &mut vec![1036, 1036], &a, 0);
        assert_eq!(parts, vec![(3133, 400), (1037, 875)]);
    }

    #[test]
    fn nothing_when_no_component_affordable() {
        let a = assets();
        let me = player("Chogath", Team::Order, "TOP", &[], 0);
        assert_eq!(next_item(&[3071], &me, 349.0, &a), None);
        // Item sem componentes que não dá: nada (não há parte para sugerir).
        assert_eq!(next_item(&[1037], &me, 874.0, &a), None);
    }

    #[test]
    fn full_inventory_takes_no_loose_component() {
        let a = assets();
        // Seis casas ocupadas (o berloque e a poção empilhada contam como as casas que ocupam).
        let six = [2003, 1001, 1037, 1037, 1037, 1037];
        let mut bag: Vec<i64> = six.to_vec();
        bag.push(3340);
        let me = player("Chogath", Team::Order, "TOP", &bag, 0);
        // O item inteiro aparece mesmo com a mochila cheia (como antes do componente existir).
        assert_eq!(
            next_item(&[3133], &me, 9999.0, &a).map(|n| (n.id, n.part)),
            Some((3133, None))
        );
        // O 3071 junta uma picareta: ele aparece; e, sem ouro para ele, só a parte que também
        // junta algo da mochila (nenhuma: o martelo não usa a picareta).
        assert_eq!(
            next_item(&[3071], &me, 9999.0, &a).map(|n| (n.id, n.part, n.cost)),
            Some((3071, None, 2125))
        );
        assert_eq!(next_item(&[3071], &me, 2000.0, &a), None);
        // Uma casa livre (sem a poção): volta a sugerir a parte.
        let me = player("Chogath", Team::Order, "TOP", &six[1..], 0);
        assert_eq!(
            next_item(&[3133], &me, 9999.0, &a).map(|n| n.id),
            Some(3133)
        );
        assert_eq!(
            next_item(&[3071], &me, 2000.0, &a).map(|n| n.part),
            Some(Some(3133))
        );
    }

    /// Itens que não se compram, com a estrutura do `items.json` do cliente (conferida em
    /// 2026-11-27): o do suporte sai por missão, a bota de nível 3 é de graça a partir da de nível 2
    /// (mesmo preço total) e a Muramana vem sozinha da Manamune (`specialRecipe`).
    fn upgrade_assets() -> Assets {
        let mut a = assets();
        let mut special = |id, price, from: &[i64], special| {
            let mut i = item(price, from, &[]);
            i.special = special;
            a.items.insert(id, i);
        };
        special(3865, 400, &[], 0); // World Atlas (o que se compra)
        special(3866, 400, &[], 3865); // Runic Compass
        special(3867, 400, &[], 3866); // Bounty of Worlds
        special(3877, 400, &[3867], 0); // Bloodsong: preço 0 a partir do Bounty
        special(3006, 1100, &[1001], 0); // bota de nível 2
        special(3172, 1100, &[3006], 0); // bota de nível 3
        special(3004, 2900, &[1037], 0); // "Manamune" (inventada sobre a picareta)
        special(3042, 2900, &[], 3004); // "Muramana"
        a
    }

    #[test]
    fn item_root_follows_upgrades_you_never_buy() {
        let a = upgrade_assets();
        assert_eq!(a.item_root(3877), 3865);
        assert_eq!(a.item_root(3867), 3865);
        assert_eq!(a.item_root(3172), 3006);
        assert_eq!(a.item_root(3042), 3004);
        // Itens comuns (e desconhecidos) ficam como estão.
        assert_eq!(a.item_root(3071), 3071);
        assert_eq!(a.item_root(3006), 3006);
        assert_eq!(a.item_root(99999), 99999);
    }

    #[test]
    fn next_item_skips_the_boots_when_another_pair_was_bought() {
        let mut a = assets();
        let boots = ["Boots"];
        a.items.insert(3006, item(1100, &[1001], &boots));
        a.items.insert(3111, item(1250, &[1001], &boots));
        a.items.insert(3173, item(1250, &[3111], &boots)); // nível 3 da 3111
        a.items.insert(2422, item(300, &[], &boots)); // Botas Levemente Mágicas
        a.items.insert(223111, item(500, &[], &boots)); // sem componentes (Arena)
        let path = [3006, 3071];
        let next = |owned: &[i64]| {
            let me = player("Jinx", Team::Order, "BOTTOM", owned, 0);
            next_item(&path, &me, 5000.0, &a).map(|n| (n.id, n.cost))
        };
        // sem bota, ou só com a simples: a do build (descontando a simples)
        assert_eq!(next(&[]), Some((3006, 1100)));
        assert_eq!(next(&[1001]), Some((3006, 800)));
        assert_eq!(next(&[2422]), Some((3006, 1100)));
        // outra bota completa, de qualquer nível: pula para o próximo item
        for other in [3111, 3173, 223111] {
            assert_eq!(next(&[other]), Some((3071, 3000)), "com {other}");
        }
        assert_eq!(next(&[3006]), Some((3071, 3000)));
        assert_eq!(next(&[3111, 3071]), None);
    }

    #[test]
    fn next_item_skips_quest_upgrades() {
        let a = upgrade_assets();
        let path = [3877, 3172, 3071];
        // Sem o item do suporte: o lembrete é o World Atlas (o Bloodsong não se compra).
        let me = player("Lulu", Team::Order, "UTILITY", &[], 0);
        assert_eq!(
            next_item(&path, &me, 500.0, &a),
            Some(NextItem {
                id: 3865,
                cost: 400,
                part: None,
            })
        );
        // Com o Atlas (ou o Compass, no meio da missão): o próximo é a bota de nível 2. Antes o
        // Bloodsong ficava no lembrete por 400 até a missão acabar.
        for quest in [3865, 3866, 3867, 3877] {
            let me = player("Lulu", Team::Order, "UTILITY", &[quest], 0);
            assert_eq!(
                next_item(&path, &me, 1100.0, &a),
                Some(NextItem {
                    id: 3006,
                    cost: 1100,
                    part: None,
                }),
                "com {quest}"
            );
        }
        // Com a bota de nível 2, a de nível 3 não trava o lembrete (custava 0 e parava tudo).
        let me = player("Lulu", Team::Order, "UTILITY", &[3865, 3006], 0);
        assert_eq!(
            next_item(&path, &me, 3000.0, &a),
            Some(NextItem {
                id: 3071,
                cost: 3000,
                part: None,
            })
        );
        // Muramana no build com a Manamune na mochila: já tem.
        let me = player("Ezreal", Team::Order, "BOTTOM", &[3004], 0);
        assert_eq!(next_item(&[3042], &me, 9999.0, &a), None);
    }

    #[test]
    fn items_value_skips_consumables_and_trinkets() {
        let a = assets();
        assert_eq!(items_value(&[(3071, 1), (2003, 2), (3340, 1)], &a), 3000);
        assert_eq!(items_value(&[(9999, 1)], &a), 0);
    }
}
