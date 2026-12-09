//! Dados estáticos lidos do próprio cliente (nomes em pt-BR, ícones), sem Data Dragon.

use crate::lcu::{Lcu, LcuError};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Champion {
    pub id: i64,
    pub name: String,
    pub alias: String,
    /// Classes do cliente ("mage", "marksman"…), para as cartas do ARAM: Desordem.
    #[serde(default)]
    pub roles: Vec<String>,
}

/// Carta (augment) do ARAM: Desordem, no idioma do cliente.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Augment {
    /// `augmentNameId` normalizado (`augment_key`): casa com os ids do arammayhem.com.
    pub key: String,
    pub name: String,
    pub icon: String,
}

/// Nome interno da carta sem prefixo do modo, caixa e separadores: "ARAM_Upgrade_IE" → "upgradeie".
pub fn augment_key(id: &str) -> String {
    id.strip_prefix("ARAM_")
        .unwrap_or(id)
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Named {
    pub name: String,
    pub icon: String,
    /// Só itens: `categories` do `items.json` do cliente (ex. "Armor", "SpellBlock", "Boots",
    /// "Consumable", "Trinket"). Vazio nas runas e feitiços.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub categories: Vec<String>,
    /// Só itens: preço total (`priceTotal`), para o overlay (ouro em itens, próximo item).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub price: u32,
    /// Só itens: componentes (`from`), para descontar o que você já tem.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub from: Vec<i64>,
    /// Só itens: `specialRecipe` = item que vira este sozinho, sem compra (Manamune → Muramana,
    /// World Atlas → Runic Compass → Bounty of Worlds). 0 nos itens comuns.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub special: i64,
    /// Só feitiços: recarga base em segundos (`cooldown` do `summoner-spells.json`).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub cooldown: u32,
}

fn is_zero<T: Default + PartialEq>(x: &T) -> bool {
    *x == T::default()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Style {
    pub id: i64,
    pub name: String,
    pub icon: String,
    /// Runas da árvore (keystones + fileiras normais), sem os fragmentos.
    pub perks: Vec<i64>,
    /// As mesmas runas por fileira (`slots[0]` = keystones), para achar as alternativas de cada escolha.
    pub slots: Vec<Vec<i64>>,
}

/// Cópia em disco (`assets.json` na pasta de cache) da última vez que o cliente respondeu: com ela
/// a janela mostra campeões e runas, busca builds e monta a sua página de runas sem o cliente aberto.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Assets {
    pub champions: HashMap<i64, Champion>,
    pub items: HashMap<i64, Named>,
    pub perks: HashMap<i64, Named>,
    pub styles: Vec<Style>,
    pub spells: HashMap<i64, Named>,
    /// Fileiras dos fragmentos (ataque, flexível, defesa), iguais em todas as árvores.
    #[serde(rename = "shardSlots")]
    pub shard_slots: Vec<Vec<i64>>,
    /// Cartas do ARAM: Desordem (vazio se o cliente não tem os arquivos).
    pub augments: Vec<Augment>,
}

/// Grava num temporário ao lado e troca pelo nome final: quem lê (outra tarefa, ou o app na
/// próxima abertura) nunca vê o arquivo pela metade, e duas gravações do mesmo arquivo ao mesmo
/// tempo não se misturam (cada uma tem o seu temporário; vale a última troca).
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    static SEQ: AtomicU32 = AtomicU32::new(0);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(format!(
        ".{}-{}.tmp",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::Relaxed)
    ));
    let tmp = PathBuf::from(tmp);
    let r = std::fs::write(&tmp, bytes).and_then(|()| std::fs::rename(&tmp, path));
    if r.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    r
}

/// Arte da aparência base no arquivo do campeão (`v1/champions/{id}.json`).
pub fn splash_path(champion: &Value) -> Option<&str> {
    let skins = champion["skins"].as_array()?;
    let base = skins
        .iter()
        .find(|s| s["isBase"].as_bool() == Some(true))
        .or(skins.first())?;
    base["splashPath"]
        .as_str()
        .filter(|p| p.starts_with("/lol-game-data/assets/") && !p.contains(".."))
}

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}

fn named_map(list: &Value) -> HashMap<i64, Named> {
    list.as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| {
            let id = e.get("id")?.as_i64()?;
            Some((
                id,
                Named {
                    name: s(e, "name"),
                    icon: s(e, "iconPath"),
                    categories: e
                        .get("categories")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(|c| c.as_str().map(String::from))
                        .collect(),
                    cooldown: e
                        .get("cooldown")
                        .and_then(Value::as_f64)
                        .map_or(0, |c| c.max(0.0) as u32),
                    price: e
                        .get("priceTotal")
                        .and_then(Value::as_u64)
                        .and_then(|p| u32::try_from(p).ok())
                        .unwrap_or(0),
                    from: e
                        .get("from")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(|v| {
                            v.as_i64()
                                .or_else(|| v.as_str().and_then(|s| s.parse().ok()))
                        })
                        .collect(),
                    special: e.get("specialRecipe").and_then(Value::as_i64).unwrap_or(0),
                },
            ))
        })
        .collect()
}

/// Slug do campeão no lolalytics: alias em minúsculas só com letras/dígitos.
/// Conferido em 2026-11-19 contra os 173 campeões do cliente; a única exceção é o Wukong.
pub fn lolalytics_slug(alias: &str) -> String {
    let slug: String = alias
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    match slug.as_str() {
        "monkeyking" => "wukong".to_string(),
        _ => slug,
    }
}

impl Assets {
    pub fn from_values(
        champs: &Value,
        items: &Value,
        perks: &Value,
        styles: &Value,
        spells: &Value,
    ) -> Self {
        let champions = champs
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|e| {
                let id = e.get("id")?.as_i64()?;
                // ids < 1 = "nenhum"; > 9999 = variantes de modos especiais
                (1..=9999).contains(&id).then(|| {
                    (
                        id,
                        Champion {
                            id,
                            name: s(e, "name"),
                            alias: s(e, "alias"),
                            roles: e
                                .get("roles")
                                .and_then(Value::as_array)
                                .into_iter()
                                .flatten()
                                .filter_map(|r| r.as_str().map(String::from))
                                .collect(),
                        },
                    )
                })
            })
            .collect();
        let rows = |st: &Value, stat_mods: bool| -> Vec<Vec<i64>> {
            st.get("slots")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter(|slot| {
                    (slot.get("type").and_then(Value::as_str) == Some("kStatMod")) == stat_mods
                })
                .map(|slot| {
                    slot.get("perks")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_i64)
                        .collect()
                })
                .collect()
        };
        let style_list = styles
            .get("styles")
            .and_then(Value::as_array)
            .map_or(&[][..], Vec::as_slice);
        let shard_slots = style_list
            .iter()
            .map(|st| rows(st, true))
            .find(|r| !r.is_empty())
            .unwrap_or_default();
        let styles = style_list
            .iter()
            .filter_map(|st| {
                let id = st.get("id")?.as_i64()?;
                let slots = rows(st, false);
                Some(Style {
                    id,
                    name: s(st, "name"),
                    icon: s(st, "iconPath"),
                    perks: slots.iter().flatten().copied().collect(),
                    slots,
                })
            })
            .collect();
        Self {
            champions,
            items: named_map(items),
            perks: named_map(perks),
            styles,
            spells: named_map(spells),
            shard_slots,
            augments: Vec::new(),
        }
    }

    /// Cartas do ARAM: Desordem: as de `cherry-augments.json` (todas, com as da Arena) que estão na
    /// lista do modo ("KIWI") em `augment-lists.json`.
    pub fn augments_from_values(augments: &Value, lists: &Value) -> Vec<Augment> {
        let in_mode: HashSet<&str> = lists
            .as_array()
            .into_iter()
            .flatten()
            .filter(|l| l.get("modeName").and_then(Value::as_str) == Some("KIWI"))
            .filter_map(|l| l.get("augmentList")?.as_array())
            .flatten()
            .filter_map(|p| p.as_str()?.rsplit('/').next())
            .collect();
        augments
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|a| {
                let id = a.get("augmentNameId")?.as_str()?;
                in_mode.contains(id).then(|| Augment {
                    key: augment_key(id),
                    name: s(a, "nameTRA"),
                    icon: s(a, "augmentSmallIconPath"),
                })
            })
            .filter(|a| !a.name.is_empty())
            .collect()
    }

    /// Os cinco arquivos ao mesmo tempo (só GET local).
    pub async fn load(lcu: &Lcu) -> Result<Self, LcuError> {
        let (champs, items, perks, styles, spells) = futures_util::future::try_join5(
            lcu.get("/lol-game-data/assets/v1/champion-summary.json"),
            lcu.get("/lol-game-data/assets/v1/items.json"),
            lcu.get("/lol-game-data/assets/v1/perks.json"),
            lcu.get("/lol-game-data/assets/v1/perkstyles.json"),
            lcu.get("/lol-game-data/assets/v1/summoner-spells.json"),
        )
        .await?;
        let mut all = Self::from_values(&champs, &items, &perks, &styles, &spells);
        // Cartas do Desordem: sem elas (cliente antigo), o resto do app funciona igual.
        let (augments, lists) = futures_util::future::join(
            lcu.get("/lol-game-data/assets/v1/cherry-augments.json"),
            lcu.get("/lol-game-data/assets/v1/augment-lists.json"),
        )
        .await;
        if let (Ok(augments), Ok(lists)) = (augments, lists) {
            all.augments = Self::augments_from_values(&augments, &lists);
        }
        Ok(all)
    }

    /// Árvore de uma runa. Runas "splashable" podem aparecer em mais de uma árvore;
    /// `prefer` desempata (ex.: a primária ao procurar a secundária deve ser evitada).
    pub fn style_of_perk(&self, perk: i64, avoid: Option<i64>) -> Option<i64> {
        let mut found = self
            .styles
            .iter()
            .filter(|st| st.perks.contains(&perk))
            .map(|st| st.id);
        let first = found.next()?;
        if Some(first) != avoid {
            return Some(first);
        }
        found.next().or(Some(first))
    }

    /// Árvore secundária: a que contém as duas runas e não é a primária.
    pub fn secondary_style(&self, perks: &[i64], primary: i64) -> Option<i64> {
        self.styles
            .iter()
            .find(|st| st.id != primary && perks.iter().all(|p| st.perks.contains(p)))
            .map(|st| st.id)
            .or_else(|| {
                perks
                    .first()
                    .and_then(|p| self.style_of_perk(*p, Some(primary)))
            })
    }

    /// Cópia salva da última conexão (`None` se nunca houve, ou se o arquivo não serve).
    pub fn load_cached(path: &Path) -> Option<Self> {
        let a: Self = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
        (!a.champions.is_empty() && !a.styles.is_empty()).then_some(a)
    }

    pub fn save_cached(&self, path: &Path) -> std::io::Result<()> {
        write_atomic(
            path,
            &serde_json::to_vec(self).map_err(std::io::Error::other)?,
        )
    }

    /// Ícones das runas e das árvores (os que o editor de página precisa sem o cliente).
    pub fn rune_icons(&self) -> Vec<String> {
        self.perks
            .values()
            .map(|p| &p.icon)
            .chain(self.styles.iter().map(|s| &s.icon))
            .filter(|i| !i.is_empty())
            .cloned()
            .collect()
    }

    /// Ícones que a janela mostra e vale ter no disco: runas e árvores, campeões, feitiços e itens
    /// compráveis (as variantes de Arena/ARAM sem preço repetem o ícone de um deles). Sem repetidos.
    pub fn window_icons(&self) -> Vec<String> {
        let champions = self
            .champions
            .keys()
            .map(|id| format!("/lol-game-data/assets/v1/champion-icons/{id}.png"));
        let named = self
            .spells
            .values()
            .chain(self.items.values().filter(|i| i.price > 0))
            .map(|n| n.icon.clone())
            .filter(|i| !i.is_empty());
        let mut seen = HashSet::new();
        self.rune_icons()
            .into_iter()
            .chain(champions)
            .chain(named)
            .filter(|i| seen.insert(i.clone()))
            .collect()
    }

    pub fn champion(&self, id: i64) -> Option<&Champion> {
        self.champions.get(&id)
    }

    /// O item tem essa categoria no cliente (ex. "Armor")?
    /// Item que se compra para ter `id`: sobe pelos itens que não se compram. São os que vêm
    /// sozinhos de outro (`specialRecipe`: Muramana, Runic Compass, Bounty of Worlds) e os de um
    /// componente só sem custo de receita, liberados por missão (Bloodsong e os outros do suporte
    /// saem do Bounty of Worlds; as botas de nível 3 saem das de nível 2). Itens comuns: o próprio.
    pub fn item_root(&self, mut id: i64) -> i64 {
        for _ in 0..8 {
            let Some(item) = self.items.get(&id) else {
                break;
            };
            id = match item.from.as_slice() {
                _ if item.special != 0 => item.special,
                [only] if self.items.get(only).is_some_and(|c| c.price == item.price) => *only,
                _ => break,
            };
        }
        id
    }

    pub fn item_has(&self, id: i64, category: &str) -> bool {
        self.items
            .get(&id)
            .is_some_and(|i| i.categories.iter().any(|c| c == category))
    }

    /// Bota completa (nível 2 ou 3). As simples (Botas, Botas Levemente Mágicas) custam 300 e não
    /// têm componentes; as completas têm, ou custam 500 ou mais (conferido no `items.json`, 16.23).
    pub fn is_finished_boots(&self, id: i64) -> bool {
        self.item_has(id, "Boots")
            && self
                .items
                .get(&id)
                .is_some_and(|i| !i.from.is_empty() || i.price >= 500)
    }

    pub fn item_name(&self, id: i64) -> String {
        self.items
            .get(&id)
            .map(|n| n.name.clone())
            .unwrap_or_else(|| crate::t!("item.unknown", id = id))
    }
}

#[cfg(test)]
pub use tests::sample as sample_assets;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn mayhem_augments_come_from_the_mode_list() {
        let augments = json!([
            {"id": 1, "augmentNameId": "ARAM_Upgrade_IE", "nameTRA": "Gume", "augmentSmallIconPath": "/a.png"},
            {"id": 2, "augmentNameId": "Arena_Only", "nameTRA": "Arena", "augmentSmallIconPath": "/b.png"},
            {"id": 3, "augmentNameId": "ARAM_NoName", "nameTRA": ""}
        ]);
        let lists = json!([
            {"modeName": "CHERRY", "augmentList": ["Maps/X/Arena_Only"]},
            {"modeName": "KIWI", "augmentList": ["Maps/X/ARAM_Upgrade_IE", "Maps/X/ARAM_NoName"]}
        ]);
        let a = Assets::augments_from_values(&augments, &lists);
        assert_eq!(a.len(), 1);
        assert_eq!(
            (a[0].key.as_str(), a[0].name.as_str()),
            ("upgradeie", "Gume")
        );
        assert_eq!(augment_key("upgrade_ie"), a[0].key);
        assert!(Assets::augments_from_values(&json!({}), &json!(null)).is_empty());
    }

    pub fn sample() -> Assets {
        let styles = json!({"styles": [
            {"id": 8100, "name": "Dominação", "iconPath": "", "slots": [
                {"type": "kKeyStone", "perks": [9923, 8112]},
                {"type": "kMixedRegularSplashable", "perks": [8126, 8139]},
                {"type": "kMixedRegularSplashable", "perks": [8140, 8136]},
                {"type": "kMixedRegularSplashable", "perks": [8106, 8135]},
                {"type": "kStatMod", "perks": [5008, 5005, 5007]},
                {"type": "kStatMod", "perks": [5008, 5010, 5001]},
                {"type": "kStatMod", "perks": [5011, 5013, 5001]}]},
            {"id": 8200, "name": "Feitiçaria", "iconPath": "", "slots": [
                {"type": "kKeyStone", "perks": [8214]},
                {"type": "kMixedRegularSplashable", "perks": [8224, 8226]},
                {"type": "kMixedRegularSplashable", "perks": [8234, 8233]},
                {"type": "kMixedRegularSplashable", "perks": [8236, 8237]}]},
            {"id": 8400, "name": "Determinação", "iconPath": "", "slots": [
                {"type": "kKeyStone", "perks": [8437]},
                {"type": "kMixedRegularSplashable", "perks": [8446]},
                {"type": "kMixedRegularSplashable", "perks": [8242]}]},
        ]});
        let champs = json!([{"id": -1, "name": "Nenhum", "alias": "None"},
            {"id": 31, "name": "Cho'Gath", "alias": "Chogath"},
            {"id": 62, "name": "Wukong", "alias": "MonkeyKing"}]);
        // Nomes e categorias no formato do cliente; 3111 fica de fora de propósito (testes de botas).
        let items = json!([{"id": 3084, "name": "Coração de Aço", "iconPath": "/x.png", "categories": ["Health", "HealthRegen"]},
            {"id": 1102, "name": "Filhote de Brasa", "iconPath": "", "categories": ["Jungle"]},
            {"id": 2003, "name": "Poção de Vida", "iconPath": "", "categories": ["HealthRegen", "Consumable", "Lane", "Jungle"]},
            {"id": 2055, "name": "Sentinela de Controle", "iconPath": "", "categories": ["Consumable", "Vision"]},
            {"id": 3009, "name": "Botas da Rapidez", "iconPath": "", "categories": ["Boots"]},
            {"id": 3152, "name": "Cinto-foguete Hextec", "iconPath": "", "categories": ["SpellDamage"]},
            {"id": 3068, "name": "Égide de Fogo Solar", "iconPath": "", "categories": ["Health", "Armor", "Aura"]},
            {"id": 3047, "name": "Botas Galvanizadas de Aço", "iconPath": "", "categories": ["Armor", "Boots"]},
            {"id": 2502, "name": "Desespero Eterno", "iconPath": "", "categories": ["Health", "Armor"]},
            {"id": 3742, "name": "Couraça do Defunto", "iconPath": "", "categories": ["Health", "Armor"]},
            {"id": 3075, "name": "Armadura de Espinhos", "iconPath": "", "categories": ["Health", "Armor"]},
            {"id": 3065, "name": "Semblante Espiritual", "iconPath": "", "categories": ["Health", "SpellBlock"]},
            {"id": 2525, "name": "Couraça Protoplasmática", "iconPath": "", "categories": ["Health", "Tenacity"]},
            {"id": 1028, "name": "Cristal de Rubi", "iconPath": "", "categories": ["Health"]},
            {"id": 1001, "name": "Botas", "iconPath": "", "categories": ["Boots"]},
            {"id": 3340, "name": "Sentinela Invisível", "iconPath": "", "categories": ["Trinket", "Vision"]}]);
        Assets::from_values(
            &champs,
            &items,
            &json!([]),
            &styles,
            &json!([{"id": 4, "name": "Flash"}]),
        )
    }

    #[test]
    fn window_icons_cover_champions_spells_and_buyable_items_once() {
        let named = |icon: &str, price: u32| Named {
            name: String::new(),
            icon: icon.into(),
            categories: Vec::new(),
            price,
            from: Vec::new(),
            special: 0,
            cooldown: 0,
        };
        let mut a = sample();
        a.items = HashMap::from([
            (3078, named("/i/trinity.png", 3333)),
            (223078, named("/i/trinity.png", 3333)), // variante com o mesmo ícone
            (663078, named("/i/arena.png", 0)),      // não se compra
            (1, named("", 300)),
        ]);
        a.spells = HashMap::from([(4, named("/s/flash.png", 0))]);
        let icons = a.window_icons();
        let has = |p: &str| icons.iter().filter(|i| *i == p).count();
        assert_eq!(has("/i/trinity.png"), 1);
        assert_eq!(has("/i/arena.png"), 0);
        assert_eq!(has("/s/flash.png"), 1);
        assert_eq!(has("/lol-game-data/assets/v1/champion-icons/31.png"), 1);
        assert!(icons.iter().all(|i| !i.is_empty()));
    }

    #[test]
    fn cached_copy_roundtrip() {
        let dir = std::env::temp_dir().join(format!("lc-assets-{}", std::process::id()));
        let path = dir.join("assets.json");
        assert!(Assets::load_cached(&path).is_none());
        let a = sample();
        a.save_cached(&path).unwrap();
        let b = Assets::load_cached(&path).unwrap();
        assert_eq!(b.champions.len(), a.champions.len());
        assert_eq!(b.styles[0].slots, a.styles[0].slots);
        assert_eq!(b.shard_slots, a.shard_slots);
        assert!(b.item_has(3047, "Armor"));
        std::fs::write(&path, b"{}").unwrap();
        assert!(
            Assets::load_cached(&path).is_none(),
            "cópia vazia não serve"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn atomic_writes_never_mix_and_leave_no_temp_files() {
        let dir = std::env::temp_dir().join(format!("lc-atomic-{}", std::process::id()));
        let path = dir.join("icons").join("x.png");
        // Várias gravações do mesmo arquivo ao mesmo tempo: no fim, uma delas inteira.
        let threads: Vec<_> = (0..8u8)
            .map(|i| {
                let path = path.clone();
                std::thread::spawn(move || write_atomic(&path, &[i; 4096]))
            })
            .collect();
        for t in threads {
            // No Windows, trocar enquanto outra troca acontece pode falhar: o arquivo continua
            // inteiro (de outra gravação) e o temporário sai.
            let _ = t.join().unwrap();
        }
        let got = std::fs::read(&path).unwrap();
        assert_eq!(got.len(), 4096);
        assert!(got.iter().all(|b| *b == got[0]));
        let left = std::fs::read_dir(path.parent().unwrap()).unwrap().count();
        assert_eq!(left, 1, "sobrou arquivo temporário");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn slugs() {
        assert_eq!(lolalytics_slug("Chogath"), "chogath");
        assert_eq!(lolalytics_slug("MonkeyKing"), "wukong");
        assert_eq!(lolalytics_slug("KSante"), "ksante");
    }

    #[test]
    fn parses_and_finds_styles() {
        let a = sample();
        assert_eq!(a.champions.len(), 2, "ignora id -1");
        assert_eq!(a.style_of_perk(9923, None), Some(8100));
        assert_eq!(a.secondary_style(&[8224, 8234], 8100), Some(8200));
        assert!(
            !a.styles[0].perks.contains(&5008),
            "fragmentos fora da árvore"
        );
        assert_eq!(a.styles[0].slots[1], vec![8126, 8139]);
        assert_eq!(a.shard_slots.len(), 3);
        assert_eq!(a.shard_slots[1], vec![5008, 5010, 5001]);
        assert!(a.item_has(3047, "Armor"));
        assert!(!a.item_has(3009, "Armor"));
        assert!(a.perks.values().all(|p| p.categories.is_empty()));
    }
}
