//! Cartas do ARAM: Desordem pela **build**: um Kog'Maw de AP e um de velocidade de ataque querem
//! cartas diferentes (sugestão de um usuário, 2026-11-30).
//!
//! - A build vira um perfil (`Profile`): quanto dela é AP, AD de habilidade, ataques, crítico,
//!   tanque, mana e cura, pelas categorias do `items.json` do cliente, cada item pesando o preço.
//!   Na partida, os itens comprados pesam cada vez mais que a build planejada (a importada, ou o
//!   estilo escolhido na janela).
//! - Cada carta diz o que precisa (`NEEDS`): classificação nossa, feita lendo o que a carta faz no
//!   16.23 (2026-11-30) e conferida com o `mBuildTags` da Riot (`kiwi.bin`, que falta em 134 das 243
//!   cartas e é por classe). Carta fora da lista (ou nova) é neutra.
//! - `Profile::fit` multiplica a nota da carta: 0,4 (a build não tem nada do que ela pede) a 1,6.

use crate::assets::Assets;
use serde::{Deserialize, Serialize};

/// Estilo da build, para mostrar e para escolher na janela.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Style {
    Ap,
    /// Ataques básicos: velocidade de ataque, crítico, efeitos ao contato.
    Attack,
    /// AD de habilidades (letalidade, lutador).
    Ad,
    Tank,
    Enchanter,
}

impl Style {
    /// Classes do cliente que costumam fazer essa build.
    pub fn roles(self) -> &'static [&'static str] {
        match self {
            Style::Ap => &["mage"],
            Style::Attack => &["marksman"],
            Style::Ad => &["fighter", "assassin"],
            Style::Tank => &["tank"],
            Style::Enchanter => &["support"],
        }
    }
}

/// Dimensões do perfil, na ordem das letras de `NEEDS`.
const DIMS: &str = "PDACTMH";
const P: usize = 0;
const D: usize = 1;
const A: usize = 2;
const C: usize = 3;
const T: usize = 4;
const M: usize = 5;
const H: usize = 6;

/// Quanto da build vai para cada lado (0 a 1; um item pode contar em mais de um).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Profile([f64; 7]);

/// Itens baratos (iniciais, poções) não dizem a build.
const MIN_PRICE: u32 = 700;
/// Ouro em itens a partir do qual a build planejada deixa de contar.
const FULL_GOLD: f64 = 5000.0;
/// Parte da build que já basta para uma carta combinar por inteiro.
const ENOUGH: f64 = 0.6;
/// Parte mínima (e vantagem sobre o segundo) para dar um nome ao estilo.
const DOMINANT: f64 = 0.5;
const LEAD: f64 = 0.15;

impl Profile {
    /// Perfil dos itens e o ouro que entrou na conta. `None` = nada que diga a build.
    fn from_items(ids: &[i64], assets: &Assets) -> Option<(Self, f64)> {
        let mut sum = [0.0; 7];
        let mut gold = 0.0;
        for id in ids {
            let Some((d, price)) = item_dims(*id, assets) else {
                continue;
            };
            for (s, x) in sum.iter_mut().zip(d) {
                *s += x * price;
            }
            gold += price;
        }
        (gold > 0.0).then(|| (Self(sum.map(|s| s / gold)), gold))
    }

    /// Perfil típico de um estilo escolhido na janela.
    pub fn of_style(style: Style) -> Self {
        let mut d = [0.0; 7];
        match style {
            Style::Ap => (d[P], d[M]) = (1.0, 0.3),
            Style::Attack => (d[A], d[C], d[D]) = (1.0, 0.5, 0.15),
            Style::Ad => (d[D], d[T]) = (1.0, 0.2),
            Style::Tank => d[T] = 1.0,
            Style::Enchanter => (d[H], d[P]) = (1.0, 0.4),
        }
        Self(d)
    }

    /// Perfil de uma build planejada (ordem de compra importada).
    pub fn of_path(path: &[i64], assets: &Assets) -> Option<Self> {
        Self::from_items(path, assets).map(|(p, _)| p)
    }

    /// O que você comprou misturado com o planejado: com pouco ouro em itens vale o plano; com
    /// `FULL_GOLD` (uns dois itens), só o que está na mochila.
    pub fn of_game(owned: &[i64], plan: Option<Self>, assets: &Assets) -> Option<Self> {
        match (Self::from_items(owned, assets), plan) {
            (None, plan) => plan,
            (Some((mine, _)), None) => Some(mine),
            (Some((mine, gold)), Some(plan)) => {
                let w = (gold / FULL_GOLD).min(1.0);
                let mut d = [0.0; 7];
                for (i, x) in d.iter_mut().enumerate() {
                    *x = mine.0[i] * w + plan.0[i] * (1.0 - w);
                }
                Some(Self(d))
            }
        }
    }

    /// O estilo que manda na build; `None` = misturada.
    pub fn style(&self) -> Option<Style> {
        let d = &self.0;
        let mut all = [
            (Style::Ap, d[P]),
            (Style::Attack, d[A].max(d[C])),
            (Style::Ad, d[D]),
            (Style::Tank, d[T]),
            (Style::Enchanter, d[H]),
        ];
        all.sort_by(|a, b| b.1.total_cmp(&a.1));
        (all[0].1 >= DOMINANT && all[0].1 - all[1].1 >= LEAD).then_some(all[0].0)
    }

    /// Quanto a carta combina com a build: 1 = neutra; 0,4 = a build não tem nada do que ela pede;
    /// 1,6 = combina por inteiro. Carta com mais de uma letra serve para qualquer uma delas.
    pub fn fit(&self, card_id: &str) -> f64 {
        let Some((_, needs)) = NEEDS.iter().find(|(id, _)| *id == card_id) else {
            return 1.0;
        };
        let best = needs
            .chars()
            .filter_map(|c| DIMS.find(c))
            .map(|i| self.0[i])
            .fold(0.0, f64::max);
        0.4 + 1.2 * (best / ENOUGH).min(1.0)
    }

    /// Perfil arredondado: só refaz a ordem das cartas quando a build muda de verdade.
    pub fn rounded(&self) -> [u8; 7] {
        self.0.map(|x| (x * 10.0).round().clamp(0.0, 10.0) as u8)
    }
}

/// Perfil de um item (cada dimensão de 0 a 1) e o preço; `None` = item que não diz a build
/// (barato, botas, consumível, berloque).
fn item_dims(id: i64, assets: &Assets) -> Option<([f64; 7], f64)> {
    let item = assets.items.get(&id)?;
    let has = |c: &str| item.categories.iter().any(|x| x == c);
    if item.price < MIN_PRICE || has("Boots") || has("Consumable") || has("Trinket") {
        return None;
    }
    let price = f64::from(item.price);
    let (ap, ad) = (has("SpellDamage"), has("Damage"));
    let (speed, crit) = (has("AttackSpeed"), has("CriticalStrike"));
    let offense = ap || ad || speed || crit;
    // Velocidade de ataque com redução de recarga (Força da Trindade): lutador, não atirador.
    let haste = has("AbilityHaste") || has("CooldownReduction");
    let tanky = has("Armor") || has("SpellBlock") || has("Health");
    // Itens de encantador: regeneração de mana sem mana (Pedra Lunar, Redenção, Mikael…).
    let heal = has("ManaRegen") && !has("Mana") && !ad;
    let mut d = [0.0; 7];
    d[P] = match (ap, ad || heal) {
        (true, false) => 1.0,
        (true, true) => 0.4,
        _ => 0.0,
    };
    d[D] = match (ad, speed, crit) {
        (true, false, false) => 1.0,
        (true, true, _) if haste => 0.7,
        (true, false, true) => 0.4,
        (true, true, _) => 0.15,
        _ => 0.0,
    };
    d[A] = match (speed, crit) {
        (true, _) if ap && !ad => 0.6,
        (true, _) if ad && haste => 0.5,
        (true, _) => 1.0,
        (false, true) => 0.6,
        _ => 0.0,
    };
    d[C] = f64::from(u8::from(crit));
    d[T] = match (tanky, offense || heal) {
        (true, false) => 1.0,
        (true, true) => 0.35,
        _ => 0.0,
    };
    d[M] = f64::from(u8::from(has("Mana")));
    d[H] = f64::from(u8::from(heal));
    Some((d, price))
}

/// Abaixo disso o item de dano não combina com o núcleo (cosseno entre os perfis).
const OFF_BELOW: f64 = 0.3;
/// A partir disso o item combina com o núcleo.
const FIT_FROM: f64 = 0.5;

/// Um núcleo (`builtBootSet3`) visto como build: o estilo e o que combina com ele. A janela mostra
/// os núcleos pelo estilo para o jogador escolher, e o conjunto de itens, o lembrete do overlay e
/// a janela põem os itens que combinam na frente e tiram os de dano que não combinam (um Kog'Maw
/// de velocidade de ataque não leva Capuz da Morte no 4º item só porque os de AP compram).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CoreFit {
    /// Estilo do núcleo; `None` = misturado (ou sem item que diga a build).
    pub style: Option<Style>,
    /// Itens que combinam com o núcleo.
    pub fit: Vec<i64>,
    /// Itens de dano (ou cura) de outra build. Itens só de defesa nunca entram aqui.
    pub off: Vec<i64>,
}

/// O `CoreFit` de cada núcleo, na ordem de `cores`, olhando os `items` do build (posições e
/// situacionais; botas não dizem a build e ficam neutras).
pub fn core_fit(cores: &[Vec<i64>], items: &[i64], assets: &Assets) -> Vec<CoreFit> {
    let dims: Vec<(i64, [f64; 7])> = items
        .iter()
        .filter_map(|id| item_dims(*id, assets).map(|(d, _)| (*id, d)))
        .collect();
    cores
        .iter()
        .map(|core| {
            let Some(profile) = Profile::of_path(core, assets) else {
                return CoreFit::default();
            };
            let mut out = CoreFit {
                style: profile.style(),
                ..Default::default()
            };
            for (id, d) in &dims {
                match cosine(&profile.0, d) {
                    Some(c) if c >= FIT_FROM => out.fit.push(*id),
                    // Só defesa (ou mana): serve para qualquer build.
                    Some(c) if c < OFF_BELOW && [P, D, A, C, H].iter().any(|&i| d[i] > 0.0) => {
                        out.off.push(*id)
                    }
                    _ => {}
                }
            }
            out
        })
        .collect()
}

fn cosine(a: &[f64; 7], b: &[f64; 7]) -> Option<f64> {
    let dot: f64 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let norm = |v: &[f64; 7]| v.iter().map(|x| x * x).sum::<f64>().sqrt();
    let n = norm(a) * norm(b);
    (n > 0.0).then(|| dot / n)
}

/// O que cada carta pede (id do arammayhem.com): P = AP, D = AD de habilidade, A = ataques, C =
/// crítico, T = vida e resistências, M = mana, H = curas e escudos em aliados. Uma letra qualquer
/// basta. Cartas que servem para todo mundo não estão aqui.
const NEEDS: &[(&str, &str)] = &[
    ("adapt", "P"),
    ("all_for_you", "H"),
    ("archmage", "PD"),
    ("armored_impact", "T"),
    ("back_to_basics", "PDH"),
    ("bees", "PD"),
    ("big_brain", "P"),
    ("big_shot", "C"),
    ("blade_waltz", "DA"),
    ("blue_barrier", "M"),
    ("blunt_force", "DAC"),
    ("bread_and_butter", "PD"),
    ("bread_and_cheese", "PD"),
    ("bread_and_jam", "PD"),
    ("celestial_body", "TH"),
    ("circle_of_death", "TH"),
    ("courage_of_the_colossus", "T"),
    ("critical_healing", "H"),
    ("critical_rhythm", "CA"),
    ("cruelty", "PT"),
    ("dawnbringers_resolve", "T"),
    ("deft", "A"),
    ("double_defense", "TH"),
    ("double_tap", "CA"),
    ("double_time", "PD"),
    ("draw_your_sword", "AC"),
    ("dual_wield", "A"),
    ("echo_cast", "PD"),
    ("empowered_by_the_faithful", "H"),
    ("empyrean_promise", "H"),
    ("enchanting_butterflies", "H"),
    ("endless_decimation", "TD"),
    ("escapade", "DAC"),
    ("ethereal_weapon", "PA"),
    ("eureka", "P"),
    ("firebrand", "A"),
    ("first_aid_kit", "H"),
    ("flow_of_spirit", "A"),
    ("fortified", "T"),
    ("get_excited!", "A"),
    ("gift_of_the_drowned", "TD"),
    ("glass_cannon", "PDAC"),
    ("group_hug", "H"),
    ("growth_spurt", "T"),
    ("hands_off_the_talent", "A"),
    ("heavy_hitter", "TA"),
    ("heavy_is_the_crown", "PDAC"),
    ("impassable", "T"),
    ("infernal_conduit", "P"),
    ("infinite_recursion", "PDT"),
    ("its_critical", "C"),
    ("its_killing_time", "PDAC"),
    ("jeweled_bracelet", "PD"),
    ("jeweled_gauntlet", "PD"),
    ("juiced", "AM"),
    ("lich_brain", "P"),
    ("light_em_up!", "A"),
    ("lil_extra_help", "A"),
    ("lonely_warrior", "AT"),
    ("magic_missile", "PD"),
    ("marksmage", "P"),
    ("master_of_duality", "PA"),
    ("mercys_strike", "H"),
    ("mind_to_matter", "M"),
    ("mosh_monster", "T"),
    ("mystic_punch", "A"),
    ("no_mana_no_problem", "P"),
    ("ominous_pact", "P"),
    ("one_hit_wonder", "PD"),
    ("overflow", "PM"),
    ("phenomenal_evil", "P"),
    ("pin_cushion", "A"),
    ("porcupine", "T"),
    ("protein_shake", "H"),
    ("purist___caster", "PD"),
    ("pursuit_of_haste", "H"),
    ("pursuit_of_power", "H"),
    ("quest_steel_your_heart", "T"),
    ("quest_wooglets_witchcap", "P"),
    ("recursion", "PDT"),
    ("salvation", "TH"),
    ("scoped_weapons", "AC"),
    ("scopier_weapons", "AC"),
    ("scopiest_weapons", "AC"),
    ("searing_dawn", "PH"),
    ("shrink_engine", "PD"),
    ("shrink_ray", "A"),
    ("skilled_sniper", "PD"),
    ("slime_time", "T"),
    ("sonata", "HT"),
    ("sonic_boom", "H"),
    ("soul_eater", "T"),
    ("soul_siphon", "C"),
    ("sound_barrier", "H"),
    ("spell_split", "PD"),
    ("spirit_bomb", "TH"),
    ("steadfaster_presence", "T"),
    ("still_here", "A"),
    ("stuck_in_here_with_me", "T"),
    ("symphony_of_war", "A"),
    ("tank_engine", "T"),
    ("tank_it_or_leave_it", "C"),
    ("tap_dancer", "A"),
    ("third_times_the_harm", "A"),
    ("thread_the_needle", "PDAC"),
    ("tickle_monster", "A"),
    ("titans_resolve", "TD"),
    ("tooth_fairy", "PDC"),
    ("tripleshot", "PD"),
    ("trusty_weapon", "PD"),
    ("twin_fire", "C"),
    ("typhoon", "A"),
    ("ultimate_awakening", "PD"),
    ("ultimate_recursion", "PDT"),
    ("ultimate_revolution", "PD"),
    ("ultra_hydra", "DT"),
    ("upgrade_collector", "CD"),
    ("upgrade_deaths_dance", "D"),
    ("upgrade_immolate", "T"),
    ("upgrade_infinity_edge", "C"),
    ("upgrade_stormsurge", "P"),
    ("upgrade_zhonyas", "P"),
    ("void_immolation", "T"),
    ("vulnerability", "PC"),
    ("wee_woo_wee_woo", "H"),
    ("windspeakers_blessing", "H"),
    ("witchful_thinking", "P"),
    ("with_haste", "PD"),
    ("zealot", "CA"),
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::Named;

    /// Itens com as categorias do `items.json` (preços arredondados).
    pub fn assets() -> Assets {
        let item = |price: u32, cats: &[&str]| Named {
            name: String::new(),
            icon: String::new(),
            categories: cats.iter().map(|c| c.to_string()).collect(),
            price,
            from: Vec::new(),
            special: 0,
            cooldown: 0,
        };
        Assets {
            items: [
                (3118, item(2700, &["SpellDamage", "Mana", "AbilityHaste"])),
                (6653, item(3000, &["Health", "SpellDamage"])),
                (3089, item(3500, &["SpellDamage"])),
                (
                    3153,
                    item(3200, &["Damage", "AttackSpeed", "LifeSteal", "OnHit"]),
                ),
                (
                    3124,
                    item(3000, &["Damage", "AttackSpeed", "SpellDamage", "OnHit"]),
                ),
                (
                    3085,
                    item(2650, &["CriticalStrike", "AttackSpeed", "OnHit"]),
                ),
                (3142, item(2800, &["Damage", "ArmorPenetration"])),
                (
                    3078,
                    item(3300, &["Health", "Damage", "AttackSpeed", "AbilityHaste"]),
                ),
                (3071, item(3000, &["Health", "Damage", "AbilityHaste"])),
                (3084, item(3000, &["Health", "HealthRegen"])),
                (3068, item(2800, &["Health", "Armor", "Aura"])),
                (6617, item(2200, &["Health", "SpellDamage", "ManaRegen"])),
                (3222, item(2300, &["Health", "ManaRegen"])),
                (3006, item(1100, &["Boots", "AttackSpeed"])),
                (1056, item(400, &["SpellDamage", "Health"])),
                (2003, item(50, &["Consumable"])),
            ]
            .into(),
            ..Default::default()
        }
    }

    #[test]
    fn the_style_comes_from_the_items() {
        let a = assets();
        let style = |ids: &[i64]| Profile::of_path(ids, &a).and_then(|p| p.style());
        assert_eq!(style(&[3118, 6653, 3089]), Some(Style::Ap));
        assert_eq!(style(&[3006, 3153, 3124, 3085]), Some(Style::Attack));
        assert_eq!(style(&[3142]), Some(Style::Ad));
        assert_eq!(
            style(&[3078, 3071]),
            Some(Style::Ad),
            "Trindade é de lutador"
        );
        assert_eq!(style(&[3084, 3068]), Some(Style::Tank));
        assert_eq!(style(&[6617, 3222]), Some(Style::Enchanter));
        // misturada, ou só itens que não dizem nada (iniciais, botas, poções)
        assert_eq!(style(&[3089, 3142]), None);
        assert!(Profile::of_path(&[1056, 2003, 3006], &a).is_none());
        assert!(Profile::of_path(&[], &a).is_none());
        for s in [
            Style::Ap,
            Style::Attack,
            Style::Ad,
            Style::Tank,
            Style::Enchanter,
        ] {
            assert_eq!(Profile::of_style(s).style(), Some(s));
        }
    }

    #[test]
    fn core_fit_keeps_each_build_apart() {
        let a = assets();
        let ap = vec![3118, 6653, 3089];
        let on_hit = vec![3006, 3153, 3124, 3085];
        let items = [3089, 3153, 3085, 3124, 3068, 3142, 3006, 2003];
        let fits = core_fit(&[ap, on_hit, vec![1056, 2003]], &items, &a);
        assert_eq!(fits[0].style, Some(Style::Ap));
        assert_eq!(fits[0].fit, [3089]);
        assert_eq!(fits[0].off, [3153, 3085, 3142], "Guinsoo fica no meio");
        assert_eq!(fits[1].style, Some(Style::Attack));
        assert_eq!(fits[1].fit, [3153, 3085, 3124]);
        assert_eq!(fits[1].off, [3089, 3142]);
        // Defesa (Égide), botas e poções nunca saem; núcleo que não diz nada não mexe em nada.
        assert!(
            fits.iter()
                .all(|f| !f.off.contains(&3068) && !f.off.contains(&3006))
        );
        assert_eq!(fits[2], CoreFit::default());
    }

    #[test]
    fn bought_items_take_over_from_the_plan() {
        let a = assets();
        let on_hit = Profile::of_path(&[3153, 3124, 3085], &a);
        let game = |owned: &[i64]| {
            Profile::of_game(owned, on_hit, &a)
                .and_then(|p| p.style())
                .unwrap()
        };
        assert_eq!(game(&[]), Style::Attack);
        assert_eq!(game(&[1056]), Style::Attack, "item inicial não muda");
        // foi de AP: com dois itens o plano não conta mais
        assert_eq!(game(&[3118, 6653]), Style::Ap);
        assert_eq!(
            Profile::of_game(&[3118], None, &a).and_then(|p| p.style()),
            Some(Style::Ap)
        );
        assert!(Profile::of_game(&[], None, &a).is_none());
    }

    #[test]
    fn the_same_card_is_worth_different_things_in_each_build() {
        let a = assets();
        let ap = Profile::of_path(&[3118, 6653, 3089], &a).unwrap();
        let on_hit = Profile::of_path(&[3153, 3124, 3085], &a).unwrap();
        let tank = Profile::of_style(Style::Tank);
        assert!(ap.fit("witchful_thinking") > 1.5 && on_hit.fit("witchful_thinking") < 1.0);
        // carta de habilidade na build de ataques: abaixo do neutro (não ganha de uma neutra)
        assert!(on_hit.fit("purist___caster") < 0.8 && on_hit.fit("jeweled_gauntlet") < 0.8);
        assert!(on_hit.fit("dual_wield") > 1.5 && ap.fit("dual_wield") < 0.6);
        assert!(tank.fit("tank_engine") > 1.5 && ap.fit("tank_engine") < 1.0);
        assert!(tank.fit("glass_cannon") < 0.6);
        // neutra ou nova: igual para todos
        for p in [ap, on_hit, tank] {
            assert_eq!(p.fit("transmute_prismatic"), 1.0);
            assert_eq!(p.fit("carta_nova"), 1.0);
        }
    }

    #[test]
    fn the_table_is_sorted_and_uses_known_letters() {
        assert!(NEEDS.windows(2).all(|w| w[0].0 < w[1].0), "fora de ordem");
        for (id, needs) in NEEDS {
            assert!(!needs.is_empty(), "{id}");
            assert!(needs.chars().all(|c| DIMS.contains(c)), "{id}: {needs}");
        }
    }
}
