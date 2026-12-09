//! Cartas (augments) do ARAM: Desordem: quais combinam com o seu campeão.
//!
//! Fonte: base aberta do arammayhem.com (<https://arammayhem.com/data/>, CC BY 4.0, atribuição
//! "Data: arammayhem.com" na janela). Dois arquivos, buscados **só no modo Desordem**, com cache de
//! 12 h: `augments.json` (popularidade de cada carta) e `combos.json` (combos por campeão, com
//! marcas editoriais: forte, armadilha…).
//!
//! **Sem win rate**: a Riot proíbe mostrar WR de augments em sites, apps e overlays
//! ("Products cannot display win rates for Augments or Arena Mode items"), e a base não traz. A
//! ordem sai de três coisas, por raridade:
//! 1. cartas de combos do campeão marcados como fortes vêm primeiro;
//! 2. popularidade da carta (% de escolha) ajustada pela classe: quanto mais os combos da carta são
//!    de campeões da sua classe (`roles` do cliente), mais ela sobe, com suavização bayesiana;
//! 3. carta de um combo comum do campeão ganha um bônus (`COMBO_BONUS`).
//!
//! Com a build (`fit.rs`: os itens comprados e os planejados), a nota é multiplicada pelo quanto a
//! carta combina com ela, a classe passa a ser a da build (Kog'Maw de AP conta como mago) e combo que
//! não combina com a build perde a vantagem.
//!
//! Combo de uma carta só marcado como armadilha vai para "evite". Nada aqui olha as três cartas
//! oferecidas: é uma lista fixa por campeão, que já existe antes da partida. Quem lê a oferta na tela
//! (opcional) é o `offer.rs`, que só usa a ordem daqui (`Cards::ranked`).

use crate::assets::{Assets, Augment, Champion, augment_key};
use crate::fit::{Profile, Style};
use crate::i18n::Lang;
use crate::lola::USER_AGENT;
use crate::offer::normalize;
use serde::Serialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};
use tokio::sync::Mutex;

const BASE: &str = "https://arammayhem.com/data/v1/latest";
const TTL: Duration = Duration::from_secs(12 * 3600);
/// Site fora do ar: não tenta de novo a cada campeão clicado.
const RETRY: Duration = Duration::from_secs(60);
const MIN_GAP: Duration = Duration::from_millis(1000);
/// Cartas por raridade, combos e cartas a evitar que a janela mostra.
const PER_RARITY: usize = 6;
const MAX_COMBOS: usize = 4;
const MAX_AVOID: usize = 4;
/// Combos maiores que isso são listas de cartas, não uma combinação para montar.
const MAX_COMBO_SIZE: usize = 4;
/// Suavização da afinidade de classe (em combos "imaginários" com a proporção geral).
const PRIOR: f64 = 4.0;
/// A partir daqui a carta leva a marca "da sua classe".
const CLASS_LIFT: f64 = 1.3;
const COMBO_BONUS: f64 = 1.5;
/// Quanto a carta combina com a build (`Profile::fit`, 0,4 a 1,6): abaixo do primeiro não combina;
/// abaixo do segundo um combo dela não conta; a partir do terceiro leva a marca "da sua build".
const OFF_FIT: f64 = 0.6;
const COMBO_FIT: f64 = 0.8;
const BUILD_FIT: f64 = 1.4;

/// Id da carta no arammayhem.com → `augmentNameId` do cliente, quando os nomes não coincidem.
/// Conferido com as 227 cartas do 26.23 em 2026-11-30 (as outras 199 casam pelo id).
const ALIASES: &[(&str, &str)] = &[
    ("tooth_fairy", "BurstingTeeth"),
    ("upgrade_infinity_edge", "Upgrade_IE"),
    ("steadfaster_presence", "SteadfastPresence"),
    ("upgrade_deaths_dance", "Upgrade_DeathDance"),
    ("pursuit_of_haste", "SpecializedRecursion"),
    ("pursuit_of_power", "SpecializedEmpowerment"),
    ("titans_resolve", "ImTheJuggernaut"),
    ("upgrade_zhonyas", "Upgrade_ZH"),
    ("ultra_hydra", "Quest_UltraHydra"),
    ("ravenous_bind", "DarkWind"),
    ("triggered_inferno", "InfernoTriggered"),
    ("siphon", "SustainingStrike"),
    ("rite_of_ascension", "DivineDomain"),
    ("from_downtown", "BangBang"),
    ("lil_extra_help", "LittleExtraHelp"),
    ("spell_split", "Missile_Split"),
    ("pinball", "PinballSnowball"),
    ("void_immolation", "Quest_VoidImmolation"),
    ("echo_cast", "Ability_SelfAOE_DoubleCast"),
    ("holy_snowball", "GoldenSnowball"),
    ("stay_resolute", "TitansPulse"),
    ("en_passant", "EndlessHunt"),
    ("porcupine", "PinCushion"),
    ("tripleshot", "SpellVolley"),
    ("shark_bait", "FishBait"),
    ("adaptive_ward", "WardingWeapon"),
    ("rejuvenation", "RabbleRousing"),
    ("spin_me_right_round", "YouSpinMeRightRound"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Rarity {
    Silver,
    Gold,
    Prismatic,
}

/// Por que a carta está na lista.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Tag {
    /// Só a popularidade.
    Popular,
    /// Os combos dela são, em boa parte, de campeões da sua classe.
    Class,
    /// Combina com a sua build.
    Build,
    /// Faz parte de um combo do campeão.
    Combo,
    /// Faz parte de um combo do campeão marcado como forte.
    Strong,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    /// Nome no idioma do cliente (ou o da base, se o cliente não conhece a carta).
    pub name: String,
    /// Ícone no cliente (vazio = carta que o cliente não conhece).
    pub icon: String,
    pub rarity: Rarity,
    /// % de escolha da carta no modo (todos os campeões).
    pub pick_rate: f64,
    pub tag: Tag,
    /// Não combina com a sua build.
    pub off: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComboLine {
    pub cards: Vec<Card>,
    pub strong: bool,
}

/// As cartas de um campeão (janela e overlay).
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cards {
    pub champion_id: i64,
    pub patch: String,
    /// Dia das estatísticas (AAAA-MM-DD).
    pub date: String,
    pub prismatic: Vec<Card>,
    pub gold: Vec<Card>,
    pub silver: Vec<Card>,
    pub combos: Vec<ComboLine>,
    pub avoid: Vec<Card>,
    /// A ordem leva a build em conta, e o estilo dela (`None` = misturada).
    pub by_build: bool,
    pub style: Option<Style>,
    /// Todas as cartas do modo na ordem para o campeão, sem separar raridade (`offer.rs`).
    #[serde(skip)]
    pub ranked: Vec<Ranked>,
}

/// Uma carta qualquer do modo e o lugar dela para o campeão.
#[derive(Debug, Clone, PartialEq)]
pub struct Ranked {
    pub name: String,
    /// `offer::normalize(name)`.
    pub norm: String,
    /// Menor = melhor. `None` = o cliente tem a carta, mas a base não.
    pub order: Option<usize>,
    pub tag: Tag,
    pub avoid: bool,
    /// Não combina com a sua build.
    pub off: bool,
}

#[derive(Debug)]
struct Aug {
    id: String,
    key: String,
    /// Nome por idioma da base ("en", "ja-JP"…).
    names: HashMap<String, String>,
    rarity: Rarity,
    pick_rate: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Strong,
    Normal,
    Trap,
}

#[derive(Debug)]
struct Combo {
    /// Alias do campeão em minúsculas.
    champion: String,
    /// Posições em `Data::augs` (só cartas que existem hoje).
    augs: Vec<usize>,
    /// Todas as cartas do combo ainda existem?
    complete: bool,
    kind: Kind,
}

/// As duas respostas já lidas.
#[derive(Debug)]
pub struct Data {
    patch: String,
    date: String,
    augs: Vec<Aug>,
    combos: Vec<Combo>,
}

fn text(v: &Value, ptr: &str) -> String {
    v.pointer(ptr)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

/// `rows` de um arquivo da base (só o formato que conhecemos, `schemaVersion` 1).
fn rows(v: &Value) -> Option<&Vec<Value>> {
    (v.get("schemaVersion").and_then(Value::as_i64) == Some(1))
        .then(|| v.get("rows").and_then(Value::as_array))
        .flatten()
}

impl Data {
    fn parse(augments: &Value, combos: &Value) -> Option<Self> {
        let augs: Vec<Aug> = rows(augments)?
            .iter()
            .filter(|r| r.get("retiredPatch").is_none_or(Value::is_null))
            .filter_map(|r| {
                let id = r.get("augmentId")?.as_str()?.to_string();
                let rarity = match r.get("rarity")?.as_str()? {
                    "silver" => Rarity::Silver,
                    "gold" => Rarity::Gold,
                    "prismatic" => Rarity::Prismatic,
                    _ => return None,
                };
                let key = ALIASES
                    .iter()
                    .find(|(k, _)| *k == id)
                    .map_or_else(|| augment_key(&id), |(_, v)| augment_key(v));
                let names = r
                    .get("name")
                    .and_then(Value::as_object)
                    .into_iter()
                    .flatten()
                    .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
                    .collect();
                Some(Aug {
                    id,
                    key,
                    names,
                    rarity,
                    pick_rate: r.get("pickRate").and_then(Value::as_f64).unwrap_or(0.0),
                })
            })
            .collect();
        if augs.is_empty() {
            return None;
        }
        let index: HashMap<&str, usize> = augs
            .iter()
            .enumerate()
            .map(|(i, a)| (a.id.as_str(), i))
            .collect();
        let combos = rows(combos)?
            .iter()
            .filter_map(|r| {
                let has = |t: &str| {
                    r.get("types")
                        .and_then(Value::as_array)
                        .is_some_and(|l| l.iter().any(|x| x.as_str() == Some(t)))
                };
                // "bug": vive de um defeito do jogo; não é recomendação.
                if has("bug") {
                    return None;
                }
                let ids = r.get("augmentIds")?.as_array()?;
                let mut found: Vec<usize> = Vec::with_capacity(ids.len());
                let mut complete = !ids.is_empty();
                for id in ids {
                    match id.as_str().and_then(|s| index.get(s)) {
                        Some(i) if !found.contains(i) => found.push(*i),
                        Some(_) => {}
                        None => complete = false,
                    }
                }
                let kind = if has("trap") {
                    Kind::Trap
                } else if has("god") || has("strong") || has("blackTech") {
                    Kind::Strong
                } else {
                    Kind::Normal
                };
                Some(Combo {
                    champion: r.get("championId")?.as_str()?.to_ascii_lowercase(),
                    augs: found,
                    complete,
                    kind,
                })
            })
            .collect();
        Some(Self {
            patch: text(augments, "/meta/patch"),
            date: text(augments, "/meta/statsDate"),
            augs,
            combos,
        })
    }

    /// Combos que ainda dá para montar com o campeão, e se algum é forte.
    pub fn combo_count(&self, alias: &str) -> (usize, bool) {
        self.combos
            .iter()
            .filter(|c| {
                c.complete && c.kind != Kind::Trap && c.champion.eq_ignore_ascii_case(alias)
            })
            .fold((0, false), |(n, s), c| (n + 1, s || c.kind == Kind::Strong))
    }

    /// Afinidade de cada carta com a classe do campeão: quanto a fração dos combos da carta que são
    /// de campeões da mesma classe passa da fração geral (1 = igual; sem classe, sempre 1).
    /// Com o estilo da build, a classe é a dele.
    fn class_lift(&self, champ: &Champion, assets: &Assets, style: Option<Style>) -> Vec<f64> {
        let same: HashSet<String> = assets
            .champions
            .values()
            .filter(|c| {
                c.roles.iter().any(|r| match style {
                    Some(s) => s.roles().contains(&r.as_str()),
                    None => champ.roles.contains(r),
                })
            })
            .map(|c| c.alias.to_ascii_lowercase())
            .collect();
        let mut users: Vec<HashSet<&str>> = vec![HashSet::new(); self.augs.len()];
        for c in self.combos.iter().filter(|c| c.kind != Kind::Trap) {
            for &a in &c.augs {
                users[a].insert(&c.champion);
            }
        }
        let hits = |u: &HashSet<&str>| u.iter().filter(|c| same.contains(**c)).count() as f64;
        let total: f64 = users.iter().map(|u| u.len() as f64).sum();
        let p = if total > 0.0 {
            users.iter().map(hits).sum::<f64>() / total
        } else {
            0.0
        };
        users
            .iter()
            .map(|u| {
                if p <= 0.0 {
                    return 1.0;
                }
                (((hits(u) + PRIOR * p) / (u.len() as f64 + PRIOR)) / p).clamp(0.3, 2.0)
            })
            .collect()
    }

    /// As melhores cartas para o campeão, por raridade, com os combos e o que evitar.
    /// `build` = o perfil da build (comprada ou planejada); sem ela, só o campeão.
    pub fn rank(
        &self,
        champ: &Champion,
        assets: &Assets,
        lang: Lang,
        build: Option<&Profile>,
    ) -> Cards {
        let style = build.and_then(Profile::style);
        let fits: Vec<f64> = self
            .augs
            .iter()
            .map(|a| build.map_or(1.0, |p| p.fit(&a.id)))
            .collect();
        let client: HashMap<&str, &Augment> = assets
            .augments
            .iter()
            .map(|a| (a.key.as_str(), a))
            .collect();
        let locale = lang.locale.replace('_', "-");
        let card = |i: usize, tag: Tag| {
            let a = &self.augs[i];
            let (name, icon) = match client.get(a.key.as_str()) {
                Some(c) => (c.name.clone(), c.icon.clone()),
                None => (
                    a.names
                        .get(&locale)
                        .or_else(|| a.names.get("en"))
                        .unwrap_or(&a.id)
                        .clone(),
                    String::new(),
                ),
            };
            Card {
                name,
                icon,
                rarity: a.rarity,
                pick_rate: a.pick_rate,
                tag,
                off: fits[i] < OFF_FIT,
            }
        };
        let mine: Vec<&Combo> = self
            .combos
            .iter()
            .filter(|c| c.complete && c.champion.eq_ignore_ascii_case(&champ.alias))
            .collect();
        let (traps, good): (Vec<&Combo>, Vec<&Combo>) =
            mine.into_iter().partition(|c| c.kind == Kind::Trap);
        let mut avoid: Vec<usize> = traps
            .iter()
            .filter(|c| c.augs.len() == 1)
            .map(|c| c.augs[0])
            .collect();
        avoid.sort_unstable();
        avoid.dedup();
        // Combo com uma carta da lista "evite" não é recomendado (a mesma carta não pode ser as duas
        // coisas), nem dá selo de combo às parceiras dela.
        let good: Vec<&Combo> = good
            .into_iter()
            .filter(|c| !c.augs.iter().any(|i| avoid.contains(i)))
            .collect();
        let mut in_combo: HashMap<usize, Tag> = HashMap::new();
        for c in &good {
            let tag = match c.kind {
                Kind::Strong => Tag::Strong,
                _ => Tag::Combo,
            };
            for &a in &c.augs {
                let t = in_combo.entry(a).or_insert(tag);
                *t = (*t).max(tag);
            }
        }
        let lift = self.class_lift(champ, assets, style);
        // Todas as cartas, da melhor para a pior; as armadilhas do campeão por último.
        let order: Vec<(usize, Tag)> = {
            let mut list: Vec<(usize, Tag, f64)> = (0..self.augs.len())
                .map(|i| {
                    let alone = if fits[i] >= BUILD_FIT {
                        Tag::Build
                    } else if lift[i] >= CLASS_LIFT && fits[i] >= COMBO_FIT && style.is_none() {
                        Tag::Class
                    } else {
                        Tag::Popular
                    };
                    // Combo do campeão que é de outra build não conta.
                    let tag = in_combo
                        .get(&i)
                        .copied()
                        .filter(|_| fits[i] >= COMBO_FIT)
                        .unwrap_or(alone);
                    let bonus = if tag >= Tag::Combo { COMBO_BONUS } else { 1.0 };
                    (i, tag, self.augs[i].pick_rate * lift[i] * bonus * fits[i])
                })
                .collect();
            list.sort_by(|a, b| {
                avoid
                    .contains(&a.0)
                    .cmp(&avoid.contains(&b.0))
                    .then((b.1 == Tag::Strong).cmp(&(a.1 == Tag::Strong)))
                    .then(b.2.total_cmp(&a.2))
                    .then(a.0.cmp(&b.0))
            });
            list.into_iter().map(|(i, tag, _)| (i, tag)).collect()
        };
        let top = |rarity: Rarity| -> Vec<Card> {
            order
                .iter()
                .filter(|(i, _)| self.augs[*i].rarity == rarity && !avoid.contains(i))
                .take(PER_RARITY)
                .map(|(i, tag)| card(*i, *tag))
                .collect()
        };
        // Com as do cliente que a base não tem: a leitura da tela precisa conhecer todas, para não
        // confundir uma delas com outra de nome parecido.
        let known: HashSet<&str> = self.augs.iter().map(|a| a.key.as_str()).collect();
        let ranked: Vec<Ranked> = order
            .iter()
            .enumerate()
            .map(|(n, (i, tag))| {
                let name = card(*i, *tag).name;
                Ranked {
                    norm: normalize(&name),
                    name,
                    order: Some(n),
                    tag: *tag,
                    avoid: avoid.contains(i),
                    off: fits[*i] < OFF_FIT,
                }
            })
            .chain(
                assets
                    .augments
                    .iter()
                    .filter(|a| !known.contains(a.key.as_str()))
                    .map(|a| Ranked {
                        name: a.name.clone(),
                        norm: normalize(&a.name),
                        order: None,
                        tag: Tag::Popular,
                        avoid: false,
                        off: false,
                    }),
            )
            .collect();
        let mut lines: Vec<&Combo> = good
            .iter()
            .copied()
            .filter(|c| (2..=MAX_COMBO_SIZE).contains(&c.augs.len()))
            .collect();
        // Os que combinam com a build primeiro; depois os fortes; entre iguais, o combo menor (mais
        // fácil de completar).
        let off = |c: &Combo| c.augs.iter().any(|i| fits[*i] < COMBO_FIT);
        lines.sort_by_key(|c| (off(c), c.kind != Kind::Strong, c.augs.len()));
        Cards {
            champion_id: champ.id,
            patch: self.patch.clone(),
            date: self.date.clone(),
            prismatic: top(Rarity::Prismatic),
            gold: top(Rarity::Gold),
            silver: top(Rarity::Silver),
            combos: lines
                .into_iter()
                .take(MAX_COMBOS)
                .map(|c| {
                    let strong = c.kind == Kind::Strong;
                    let tag = if strong { Tag::Strong } else { Tag::Combo };
                    ComboLine {
                        cards: c.augs.iter().map(|i| card(*i, tag)).collect(),
                        strong,
                    }
                })
                .collect(),
            avoid: avoid
                .iter()
                .take(MAX_AVOID)
                .map(|i| card(*i, Tag::Popular))
                .collect(),
            by_build: build.is_some(),
            style,
            ranked,
        }
    }
}

/// O que está na memória: os dados (com a hora em que foram lidos) e a última falha.
#[derive(Default)]
struct State {
    data: Option<(Instant, Arc<Data>)>,
    failed: Option<(Instant, String)>,
}

/// Cliente da base (cache em disco e na memória).
pub struct Mayhem {
    http: reqwest::Client,
    dir: PathBuf,
    /// Fica travado do começo ao fim da busca: quem esperava acha os dados prontos.
    state: Mutex<State>,
}

fn age(path: &Path) -> Option<Duration> {
    let modified = std::fs::metadata(path).ok()?.modified().ok()?;
    Some(
        SystemTime::now()
            .duration_since(modified)
            .unwrap_or_default(),
    )
}

fn read(path: &Path) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

impl Mayhem {
    pub fn new(dir: PathBuf) -> Self {
        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(20))
            .build()
            .expect("cliente HTTP");
        Self {
            http,
            dir,
            state: Mutex::default(),
        }
    }

    pub async fn get(&self) -> Result<Arc<Data>, String> {
        let mut st = self.state.lock().await;
        if let Some((at, d)) = &st.data
            && at.elapsed() < TTL
        {
            return Ok(d.clone());
        }
        if let Some((at, e)) = &st.failed
            && at.elapsed() < RETRY
        {
            return Err(e.clone());
        }
        match self.load().await {
            Ok(d) => {
                let d = Arc::new(d);
                st.data = Some((Instant::now(), d.clone()));
                st.failed = None;
                Ok(d)
            }
            Err(e) => {
                st.failed = Some((Instant::now(), e.clone()));
                Err(e)
            }
        }
    }

    async fn load(&self) -> Result<Data, String> {
        let (augments, fetched) = self.file("augments").await?;
        if fetched {
            tokio::time::sleep(MIN_GAP).await;
        }
        let (combos, _) = self.file("combos").await?;
        Data::parse(&augments, &combos).ok_or_else(|| crate::t!("cards.invalid"))
    }

    /// Um arquivo: cache de 12 h, depois o site; se o site falhar, o cache vencido.
    /// O `bool` diz se houve requisição.
    async fn file(&self, name: &str) -> Result<(Value, bool), String> {
        let path = self.dir.join(format!("{name}.json"));
        if age(&path).is_some_and(|a| a < TTL)
            && let Some(v) = read(&path)
        {
            return Ok((v, false));
        }
        match self.fetch(name, &path).await {
            Ok(v) => Ok((v, true)),
            Err(e) => read(&path).map(|v| (v, true)).ok_or(e),
        }
    }

    async fn fetch(&self, name: &str, path: &Path) -> Result<Value, String> {
        let fail = |e: &dyn std::fmt::Display| crate::t!("cards.unavailable", error = e);
        let resp = self
            .http
            .get(format!("{BASE}/{name}.json"))
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(|e| fail(&e))?;
        let body = resp.bytes().await.map_err(|e| fail(&e))?;
        let v: Value = serde_json::from_slice(&body).map_err(|e| fail(&e))?;
        // Só vai para o cache o formato que sabemos ler.
        if rows(&v).is_none() {
            return Err(crate::t!("cards.invalid"));
        }
        let _ = crate::assets::write_atomic(path, &body);
        Ok(v)
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use serde_json::json;

    /// arammayhem.com: cache de 12 h e 1 s entre os dois arquivos.
    #[test]
    fn polite_to_the_site() {
        assert!(TTL >= Duration::from_secs(12 * 3600));
        assert!(MIN_GAP >= Duration::from_secs(1));
    }

    fn aug(id: &str, rarity: &str, pick: f64) -> Value {
        json!({"augmentId": id, "rarity": rarity, "pickRate": pick, "retiredPatch": null,
            "name": {"en": id.to_uppercase(), "ja-JP": "カード"}})
    }

    fn combo(champ: &str, ids: &[&str], types: &[&str]) -> Value {
        json!({"championId": champ, "augmentIds": ids, "types": types})
    }

    /// Números e combos inventados, no formato da base.
    fn data() -> Data {
        let augments = json!({"schemaVersion": 1, "meta": {"patch": "26.23", "statsDate": "2026-11-29"}, "rows": [
            aug("mage_card", "gold", 40.0), aug("adc_card", "gold", 40.0), aug("plain", "gold", 50.0),
            aug("strong_rare", "gold", 2.0), aug("trap_card", "gold", 45.0), aug("tooth_fairy", "prismatic", 10.0),
            aug("combo_piece", "silver", 30.0), aug("other", "silver", 40.0),
            {"augmentId": "gone", "rarity": "gold", "pickRate": 99.0, "retiredPatch": "26.21", "name": {"en": "GONE"}},
            {"augmentId": "odd", "rarity": "nova", "pickRate": 99.0, "name": {"en": "ODD"}}
        ]});
        let combos = json!({"schemaVersion": 1, "rows": [
            combo("Lux", &["mage_card"], &[]), combo("Ahri", &["mage_card"], &[]), combo("Brand", &["mage_card"], &[]),
            combo("Jinx", &["adc_card"], &[]), combo("Ashe", &["adc_card"], &[]), combo("Sivir", &["adc_card"], &[]),
            combo("Vex", &["strong_rare"], &["god"]),
            combo("Vex", &["combo_piece", "plain"], &[]),
            combo("Vex", &["combo_piece", "tooth_fairy"], &["strong"]),
            combo("Vex", &["trap_card"], &["trap"]),
            combo("Vex", &["gone", "other"], &["god"]),
            combo("Vex", &["other"], &["bug"])
        ]});
        Data::parse(&augments, &combos).unwrap()
    }

    fn assets() -> Assets {
        let champ = |id: i64, alias: &str, role: &str| {
            (
                id,
                Champion {
                    id,
                    name: alias.into(),
                    alias: alias.into(),
                    roles: vec![role.into()],
                },
            )
        };
        Assets {
            champions: [
                champ(1, "Lux", "mage"),
                champ(2, "Ahri", "mage"),
                champ(3, "Brand", "mage"),
                champ(4, "Jinx", "marksman"),
                champ(5, "Ashe", "marksman"),
                champ(6, "Sivir", "marksman"),
                champ(7, "Vex", "mage"),
                champ(8, "Annie", "mage"),
            ]
            .into(),
            augments: vec![Augment {
                key: augment_key("BurstingTeeth"),
                name: "Fada do Dente".into(),
                icon: "/x.png".into(),
            }],
            ..Default::default()
        }
    }

    /// Cartas de exemplo (também para o teste do overlay).
    pub fn rank(id: i64) -> Cards {
        let a = assets();
        data().rank(&a.champions[&id], &a, Lang { locale: "pt_BR" }, None)
    }

    fn names(l: &[Card]) -> Vec<&str> {
        l.iter().map(|c| c.name.as_str()).collect()
    }

    #[test]
    fn class_decides_between_equally_popular_cards() {
        let mage = rank(8);
        let pos = |n: &str| mage.gold.iter().position(|x| x.name == n).unwrap();
        assert_eq!(pos("MAGE_CARD"), 1, "{:?}", names(&mage.gold));
        assert!(pos("MAGE_CARD") < pos("ADC_CARD"));
        // carta que saiu do modo e raridade desconhecida não entram
        assert!(!names(&mage.gold).contains(&"GONE"));
        assert!(mage.combos.is_empty() && mage.avoid.is_empty());
        assert_eq!(
            (mage.patch.as_str(), mage.date.as_str()),
            ("26.23", "2026-11-29")
        );
    }

    #[test]
    fn strong_combos_first_and_traps_out() {
        let vex = rank(7);
        assert_eq!(vex.gold[0].name, "STRONG_RARE");
        assert_eq!(vex.gold[0].tag, Tag::Strong);
        assert!(!names(&vex.gold).contains(&"TRAP_CARD"));
        assert_eq!(names(&vex.avoid), ["TRAP_CARD"]);
        // forte antes do comum; o combo com carta que saiu do modo não aparece
        assert_eq!(vex.combos.len(), 2);
        assert!(vex.combos[0].strong && !vex.combos[1].strong);
        assert_eq!(names(&vex.combos[1].cards), ["COMBO_PIECE", "PLAIN"]);
        let other = vex.silver.iter().find(|c| c.name == "OTHER").unwrap();
        assert!(
            other.tag < Tag::Combo,
            "combo de bug ou incompleto não conta"
        );
        assert_eq!(data().combo_count("vex"), (3, true));
        assert_eq!(data().combo_count("Annie"), (0, false));
    }

    /// Carta marcada como armadilha do campeão não aparece num combo recomendado.
    #[test]
    fn no_combo_line_with_an_avoided_card() {
        let augments = json!({"schemaVersion": 1, "meta": {}, "rows": [
            aug("bait", "gold", 30.0), aug("partner", "gold", 20.0), aug("piece", "silver", 25.0)
        ]});
        let combos = json!({"schemaVersion": 1, "rows": [
            combo("Vex", &["bait"], &["trap"]),
            combo("Vex", &["bait", "partner"], &["strong"]),
            combo("Vex", &["partner", "piece"], &[])
        ]});
        let a = assets();
        let vex = Data::parse(&augments, &combos).unwrap().rank(
            &a.champions[&7],
            &a,
            Lang { locale: "en_US" },
            None,
        );
        assert_eq!(names(&vex.avoid), ["BAIT"]);
        assert_eq!(vex.combos.len(), 1);
        assert_eq!(names(&vex.combos[0].cards), ["PARTNER", "PIECE"]);
        // A parceira não leva o selo do combo forte que saiu: fica só o do combo que aparece.
        let partner = vex.gold.iter().find(|c| c.name == "PARTNER").unwrap();
        assert_eq!(partner.tag, Tag::Combo);
    }

    #[test]
    fn every_card_has_a_place_and_traps_come_last() {
        let mut a = assets();
        a.augments.push(Augment {
            key: "soocliente".into(),
            name: "Só no Cliente".into(),
            icon: String::new(),
        });
        let c = data().rank(&a.champions[&7], &a, Lang { locale: "pt_BR" }, None);
        let get = |n: &str| c.ranked.iter().find(|r| r.name == n).unwrap();
        assert_eq!(c.ranked.len(), 9);
        let trap = get("TRAP_CARD");
        assert!(trap.avoid && trap.order == Some(7));
        assert_eq!(get("STRONG_RARE").tag, Tag::Strong);
        assert!(get("STRONG_RARE").order < get("PLAIN").order);
        assert_eq!(get("Fada do Dente").norm, "fadadodente");
        assert_eq!(get("Só no Cliente").order, None);
    }

    #[test]
    fn names_come_from_the_client() {
        let vex = rank(7);
        assert_eq!(vex.prismatic[0].name, "Fada do Dente");
        assert_eq!(vex.prismatic[0].icon, "/x.png");
        // sem a carta no cliente: o nome da base, no idioma se houver
        let a = assets();
        let ja = data().rank(&a.champions[&7], &a, Lang { locale: "ja_JP" }, None);
        assert_eq!(ja.gold[0].name, "カード");
    }

    #[test]
    fn without_roles_only_popularity() {
        let mut a = assets();
        for c in a.champions.values_mut() {
            c.roles.clear();
        }
        let c = data().rank(&a.champions[&8], &a, Lang { locale: "en_US" }, None);
        assert_eq!(names(&c.gold)[..2], ["PLAIN", "TRAP_CARD"]);
        assert!(c.gold.iter().all(|x| x.tag == Tag::Popular));
    }

    /// O mesmo campeão, duas builds: a ordem das cartas muda (e o combo da outra build não conta).
    #[test]
    fn the_build_changes_the_order() {
        let augments = json!({"schemaVersion": 1, "meta": {}, "rows": [
            aug("witchful_thinking", "gold", 40.0), aug("dual_wield", "gold", 45.0),
            aug("transmute_prismatic", "gold", 42.0), aug("typhoon", "gold", 5.0)
        ]});
        let combos = json!({"schemaVersion": 1, "rows": [
            combo("Jinx", &["typhoon"], &["god"]),
            combo("Jinx", &["witchful_thinking", "transmute_prismatic"], &[]),
            combo("Jinx", &["dual_wield", "typhoon"], &["strong"])
        ]});
        let data = Data::parse(&augments, &combos).unwrap();
        let a = assets();
        let rank = |p: Option<Profile>| {
            data.rank(&a.champions[&4], &a, Lang { locale: "en_US" }, p.as_ref())
        };
        let ap = rank(Some(Profile::of_style(Style::Ap)));
        assert!(ap.by_build && ap.style == Some(Style::Ap));
        assert_eq!(ap.gold[0].name, "WITCHFUL_THINKING");
        assert!(!ap.gold[0].off);
        let typhoon = ap.gold.iter().find(|c| c.name == "TYPHOON").unwrap();
        assert!(typhoon.off && typhoon.tag == Tag::Popular);
        assert_eq!(ap.gold[3].name, "TYPHOON", "combo forte de outra build");
        assert!(
            !ap.combos[0].strong,
            "o combo que combina vem antes do forte"
        );
        let attack = rank(Some(Profile::of_style(Style::Attack)));
        assert_eq!(names(&attack.gold)[..2], ["DUAL_WIELD", "TYPHOON"]);
        assert!(attack.combos[0].strong);
        assert!(attack.gold[3].off && attack.gold[3].name == "WITCHFUL_THINKING");
        // sem build, como antes
        let none = rank(None);
        assert!(!none.by_build && none.style.is_none());
        assert_eq!(none.gold[0].tag, Tag::Strong);
        assert!(none.gold.iter().all(|c| !c.off));
        // "da sua build": combina e não é de combo nenhum
        let r = data.rank(
            &a.champions[&8],
            &a,
            Lang { locale: "en_US" },
            Some(&Profile::of_style(Style::Ap)),
        );
        assert_eq!(r.gold[0].tag, Tag::Build);
    }

    #[test]
    fn unknown_format_is_refused() {
        let ok = json!({"schemaVersion": 1, "rows": []});
        assert!(Data::parse(&json!({"schemaVersion": 2, "rows": []}), &ok).is_none());
        assert!(Data::parse(&ok, &ok).is_none());
        assert!(Data::parse(&json!({}), &json!({})).is_none());
    }

    /// Regra da Riot: nada de win rate de augments no que vai para a janela.
    #[test]
    fn no_win_rate_reaches_the_window() {
        let v = serde_json::to_string(&rank(7)).unwrap().to_lowercase();
        assert!(!v.contains("\"wr\"") && !v.contains("win"));
    }
}
