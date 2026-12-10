//! Conquistas do progresso: o catálogo mora no repositório público `lobby-companion-achievements`
//! (pedido do usuário em 2026-12-10, "assim como os temas"), publicado no GitHub Pages
//! (`achievements.json`). Mudar uma conquista lá muda o app sem versão nova.
//!
//! De onde vem: a cópia baixada (`store/official/achievements.json`, a cada 6 h com o app aberto,
//! `watch`) vence a embutida no build (`scripts/official-achievements.mjs` → `build.rs`). Sem nenhuma
//! das duas, não há conquistas (o resto do progresso segue igual).
//!
//! O catálogo é **dado**: cada regra é uma conta sobre os fatos que o app já guarda das **suas**
//! partidas (`progress::Facts`), nunca código, endereço ou instrução. Fato, pilar, tipo de regra ou
//! formato que esta versão não conhece tira só aquela conquista (uma versão antiga continua com as
//! outras); o resto do arquivo errado (formato, tamanho) recusa o catálogo inteiro e fica o anterior.
//! O repositório confere o mesmo, estrito, no CI (`scripts/check.mjs` de lá).

use crate::progress::{Facts, Pillar};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, RwLock};
use std::time::Duration;

pub const FORMAT: &str = "lobby-companion-achievements/1";
const URL: &str = "https://nickmaglowsch.github.io/lobby-companion-achievements/achievements.json";
const MAX_BYTES: usize = 512 * 1024;
/// Cabe nos 512 KB com folga (cada uma, com os 22 idiomas, tem uns 3 KB).
const MAX_ACHIEVEMENTS: usize = 100;
const FILE: &str = "achievements.json";
const FIRST: Duration = Duration::from_secs(5);
const EVERY: Duration = Duration::from_secs(6 * 3600);
/// Os 22 arquivos de tradução da janela (`src/lib/i18n/locales/`): só estes textos ficam.
const LOCALES: [&str; 22] = [
    "en", "ar", "cs", "de", "el", "es_ES", "es_MX", "fr", "hu", "id", "it", "ja", "ko", "pl",
    "pt_BR", "ro", "ru", "th", "tr", "vi", "zh_CN", "zh_TW",
];
const FORMATS: [&str; 5] = ["int", "dec1", "dec2", "pct", "signed"];
const PLURALS: [&str; 6] = ["zero", "one", "two", "few", "many", "other"];

/// A cópia publicada na hora do build (`{}` sem ela).
const EMBEDDED: &str = include_str!(concat!(env!("OUT_DIR"), "/achievements.json"));

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Cmp {
    Eq,
    Ne,
    Ge,
    Le,
    Gt,
    Lt,
}

impl Cmp {
    fn test(self, a: f64, b: f64) -> bool {
        const E: f64 = 1e-9;
        match self {
            Self::Eq => (a - b).abs() < E,
            Self::Ne => (a - b).abs() >= E,
            Self::Ge => a >= b - E,
            Self::Le => a <= b + E,
            Self::Gt => a > b + E,
            Self::Lt => a < b - E,
        }
    }
}

/// O que conta numa conquista, partida a partida (da mais velha para a mais nova).
#[derive(Debug, Clone, PartialEq)]
pub enum Rule {
    /// O melhor valor do fato numa partida.
    Best { fact: String, sign: f64, win: bool },
    /// A soma do fato em todas.
    Total { fact: String, sign: f64, win: bool },
    /// Quantas partidas têm o fato `cmp` `value`.
    Count {
        fact: String,
        cmp: Cmp,
        value: f64,
        win: bool,
    },
    /// A maior sequência de partidas batendo uma meta do foco.
    Streak,
}

impl Rule {
    /// O fato que a regra lê (`None` = a sequência).
    pub fn fact(&self) -> Option<&str> {
        match self {
            Self::Best { fact, .. } | Self::Total { fact, .. } | Self::Count { fact, .. } => {
                Some(fact)
            }
            Self::Streak => None,
        }
    }

    /// O valor depois de uma partida: `state` é o de antes, `facts` os fatos dela (`row`) e
    /// `streak` a maior sequência até aqui. Fato que faltou na partida não conta.
    pub fn next(&self, state: f64, facts: &Map<String, Value>, streak: f64) -> f64 {
        let won = facts.get("win") == Some(&Value::Bool(true));
        match self {
            Self::Streak => streak,
            Self::Best { win: true, .. }
            | Self::Total { win: true, .. }
            | Self::Count { win: true, .. }
                if !won =>
            {
                state
            }
            Self::Best { fact, sign, .. } => {
                read(facts, fact).map_or(state, |v| state.max(v * sign))
            }
            Self::Total { fact, sign, .. } => state + read(facts, fact).map_or(0.0, |v| v * sign),
            Self::Count {
                fact, cmp, value, ..
            } => {
                let yes = read(facts, fact).is_some_and(|v| cmp.test(v, *value));
                state + f64::from(u8::from(yes))
            }
        }
    }
}

/// Campos dos fatos que não são fatos de conquista: a versão do formato (`Facts::v`) e o que a
/// análise guarda para o "Seu plano" (o que aconteceu sem você e se a regra foi cumprida; fase 3 do
/// plano de análises, 2026-12-10). Para virarem fatos do catálogo, saem daqui e entram no
/// `check.mjs` do repositório de conquistas.
const NOT_FACTS: [&str; 4] = ["v", "missedFights", "missedObjectives", "ruleKept"];

/// Os fatos de uma partida pelo nome da janela ("cs10", "firstBlood"…). Só números, sim/não e
/// vazios: listas (`deathsLog`), objetos, textos (`focus`, `lostPhase`, `rule`) e `NOT_FACTS` não
/// são fatos de conquista.
pub fn row(f: &Facts) -> Map<String, Value> {
    match serde_json::to_value(f) {
        Ok(Value::Object(mut m)) => {
            m.retain(|k, v| {
                !v.is_array()
                    && !v.is_object()
                    && !v.is_string()
                    && !NOT_FACTS.contains(&k.as_str())
            });
            m
        }
        _ => Map::new(),
    }
}

fn read(facts: &Map<String, Value>, name: &str) -> Option<f64> {
    match facts.get(name)? {
        Value::Number(n) => n.as_f64().filter(|x| x.is_finite()),
        Value::Bool(b) => Some(f64::from(u8::from(*b))),
        _ => None,
    }
}

/// Uma conquista do catálogo.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Def {
    pub id: String,
    pub pillar: Option<Pillar>,
    /// Bronze, prata e ouro (positivos e subindo).
    pub steps: [f64; 3],
    /// Também acende na partida (`progress::Live`, só para os fatos que ele conhece).
    pub live: bool,
    /// Como a janela mostra o valor: int, dec1, dec2, pct ou signed.
    pub format: String,
    #[serde(skip)]
    pub rule: Rule,
    /// Por arquivo de tradução: `name`, `desc` e as formas de plural (`desc_one`…), com `{n}`.
    pub text: BTreeMap<String, BTreeMap<String, String>>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Catalog {
    pub list: Vec<Def>,
}

/// Os nomes dos fatos que esta versão guarda (`Facts` na janela).
fn known_facts() -> HashSet<String> {
    row(&Facts::default()).into_iter().map(|(k, _)| k).collect()
}

fn valid_id(id: &str) -> bool {
    let mut c = id.chars();
    c.next().is_some_and(|x| x.is_ascii_alphabetic())
        && id.len() <= 32
        && c.all(|x| x.is_ascii_alphanumeric())
}

/// Texto que pode ir para a janela: curto, sem HTML nem link.
fn clean_text(key: &str, v: &str) -> bool {
    let max = if key == "name" { 40 } else { 120 };
    let low = v.to_ascii_lowercase();
    !v.trim().is_empty()
        && v.chars().count() <= max
        && !v.contains(['<', '>'])
        && !low.contains("://")
        && !low.contains("www.")
        && (key == "name" || v.contains("{n}"))
}

fn parse_rule(v: &Value, facts: &HashSet<String>) -> Option<Rule> {
    let o = v.as_object()?;
    let kind = o.get("kind")?.as_str()?;
    if kind == "streak" {
        return Some(Rule::Streak);
    }
    let fact = o.get("fact")?.as_str()?;
    if !facts.contains(fact) {
        return None;
    }
    let fact = fact.to_string();
    let win = match o.get("win") {
        None => false,
        Some(w) => w.as_bool()?,
    };
    let sign = match o.get("sign") {
        None => 1.0,
        Some(s) => match s.as_f64()? {
            x if x == 1.0 || x == -1.0 => x,
            _ => return None,
        },
    };
    Some(match kind {
        "best" => Rule::Best { fact, sign, win },
        "total" => Rule::Total { fact, sign, win },
        "count" => Rule::Count {
            fact,
            cmp: serde_json::from_value(o.get("cmp")?.clone()).ok()?,
            value: o.get("value")?.as_f64().filter(|x| x.is_finite())?,
            win,
        },
        _ => return None,
    })
}

/// Uma conquista do arquivo, ou `None` se esta versão não sabe ler (ela fica de fora).
fn parse_def(v: &Value, facts: &HashSet<String>) -> Option<Def> {
    let o = v.as_object()?;
    let id = o.get("id")?.as_str().filter(|id| valid_id(id))?.to_string();
    let pillar = match o.get("pillar")? {
        Value::Null => None,
        p => Some(serde_json::from_value::<Pillar>(p.clone()).ok()?),
    };
    let steps: [f64; 3] = serde_json::from_value(o.get("steps")?.clone()).ok()?;
    if !(steps.iter().all(|x| x.is_finite()) && steps[0] > 0.0 && steps[0] < steps[1])
        || steps[1] >= steps[2]
    {
        return None;
    }
    let format = o.get("format")?.as_str().filter(|f| FORMATS.contains(f))?;
    let mut text = BTreeMap::new();
    for (loc, e) in o.get("text")?.as_object()? {
        let Some(e) = e.as_object().filter(|_| LOCALES.contains(&loc.as_str())) else {
            continue;
        };
        let entry: BTreeMap<String, String> = e
            .iter()
            .filter(|(k, _)| {
                *k == "name"
                    || *k == "desc"
                    || k.strip_prefix("desc_")
                        .is_some_and(|p| PLURALS.contains(&p))
            })
            .filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string())))
            .filter(|(k, v)| clean_text(k, v))
            .collect();
        if entry.contains_key("name") && entry.contains_key("desc") {
            text.insert(loc.clone(), entry);
        }
    }
    // Sem o inglês não há para onde cair.
    if !text.contains_key("en") {
        return None;
    }
    Some(Def {
        id,
        pillar,
        steps,
        live: o.get("live")?.as_bool()?,
        format: format.to_string(),
        rule: parse_rule(o.get("rule")?, facts)?,
        text,
    })
}

impl Catalog {
    /// Lê o arquivo publicado. `Err` = o arquivo inteiro não serve (fica o catálogo anterior).
    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > MAX_BYTES {
            return Err("grande demais".into());
        }
        let v: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if v.get("format").and_then(Value::as_str) != Some(FORMAT) {
            return Err(format!("formato diferente de {FORMAT}"));
        }
        let all = v
            .get("achievements")
            .and_then(Value::as_array)
            .ok_or("sem a lista de conquistas")?;
        let facts = known_facts();
        let mut seen = HashSet::new();
        let list: Vec<Def> = all
            .iter()
            .take(MAX_ACHIEVEMENTS)
            .filter_map(|d| parse_def(d, &facts))
            .filter(|d| seen.insert(d.id.clone()))
            .collect();
        if list.is_empty() {
            return Err("nenhuma conquista legível".into());
        }
        Ok(Self { list })
    }

    fn embedded() -> Self {
        Self::parse(EMBEDDED.as_bytes()).unwrap_or_default()
    }
}

static CURRENT: LazyLock<RwLock<Arc<Catalog>>> =
    LazyLock::new(|| RwLock::new(Arc::new(Catalog::embedded())));

/// O catálogo em uso.
pub fn current() -> Arc<Catalog> {
    CURRENT
        .read()
        .map_or_else(|e| e.into_inner().clone(), |c| c.clone())
}

fn set(c: Catalog) {
    let c = Arc::new(c);
    match CURRENT.write() {
        Ok(mut w) => *w = c,
        Err(e) => *e.into_inner() = c,
    }
}

fn saved(dir: &Path) -> PathBuf {
    dir.join(FILE)
}

/// Ao abrir: a cópia baixada antes, se ainda serve, vence a embutida.
pub fn load_saved(dir: &Path) {
    if let Some(c) = std::fs::read(saved(dir))
        .ok()
        .and_then(|b| Catalog::parse(&b).ok())
    {
        set(c);
    }
}

/// Guarda e usa o catálogo baixado se mudou e serve. `true` = mudou.
fn adopt(dir: &Path, bytes: &[u8]) -> Result<bool, String> {
    let path = saved(dir);
    if std::fs::read(&path).ok().as_deref() == Some(bytes) {
        return Ok(false);
    }
    let c = Catalog::parse(bytes)?;
    let _ = std::fs::create_dir_all(dir);
    crate::assets::write_atomic(&path, bytes).map_err(|e| e.to_string())?;
    set(c);
    Ok(true)
}

/// Acompanha o catálogo publicado: ao abrir e a cada 6 h. Mudou, as janelas recarregam os textos e
/// a inicial recalcula o progresso.
pub async fn watch(app: tauri::AppHandle) {
    use tauri::{Emitter, Manager};
    let shared = app.state::<Arc<crate::app::Shared>>().inner().clone();
    let dir = shared.store.official_dir();
    load_saved(&dir);
    tokio::time::sleep(FIRST).await;
    loop {
        let got = shared.store.get_url(URL, MAX_BYTES).await;
        match got.and_then(|b| adopt(&dir, &b)) {
            Ok(true) => {
                for label in [crate::main_window::MAIN, crate::overlay::LABEL] {
                    let _ = app.emit_to(label, "achievements", ());
                }
                let _ = app.emit_to(crate::main_window::MAIN, "career", ());
            }
            Ok(false) => {}
            Err(e) => eprintln!("[conquistas] {e}"),
        }
        tokio::time::sleep(EVERY).await;
    }
}

/// O que a janela precisa para mostrar cada conquista (nome, descrição e formato).
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Info {
    pub id: String,
    pub format: String,
    pub text: BTreeMap<String, BTreeMap<String, String>>,
}

#[tauri::command]
pub fn achievement_catalog() -> Vec<Info> {
    current()
        .list
        .iter()
        .map(|d| Info {
            id: d.id.clone(),
            format: d.format.clone(),
            text: d.text.clone(),
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use serde_json::json;

    fn text(name: &str) -> Value {
        json!({ "en": { "name": name, "desc": "{n} of it", "desc_one": "{n} of it" } })
    }

    /// Um catálogo de teste com cada tipo de regra (as conquistas de verdade moram no outro
    /// repositório).
    pub(crate) fn fixture() -> Catalog {
        let def = |id: &str, pillar: Value, steps: [f64; 3], live: bool, rule: Value| {
            json!({ "id": id, "pillar": pillar, "steps": steps, "live": live, "format": "int",
                    "rule": rule, "text": text(id) })
        };
        let v = json!({
            "format": FORMAT,
            "achievements": [
                def("cs10", json!("farm"), [60.0, 70.0, 80.0], true, json!({ "kind": "best", "fact": "cs10" })),
                def("cleanLane", json!("lane"), [1.0, 5.0, 15.0], true,
                    json!({ "kind": "count", "fact": "deaths15", "cmp": "eq", "value": 0 })),
                def("epic", json!("objectives"), [10.0, 50.0, 150.0], false,
                    json!({ "kind": "total", "fact": "epicsNear" })),
                def("firstBlood", json!("early"), [1.0, 5.0, 15.0], true,
                    json!({ "kind": "count", "fact": "firstBlood", "cmp": "eq", "value": 1 })),
                def("comeback", json!("mid"), [2000.0, 4000.0, 6000.0], false,
                    json!({ "kind": "best", "fact": "teamGold20", "sign": -1, "win": true })),
                def("multi", Value::Null, [2.0, 3.0, 4.0], true, json!({ "kind": "best", "fact": "multi" })),
                def("streak", Value::Null, [3.0, 5.0, 10.0], false, json!({ "kind": "streak" })),
            ]
        });
        Catalog::parse(v.to_string().as_bytes()).unwrap()
    }

    #[test]
    fn reads_every_kind_of_rule() {
        let c = fixture();
        assert_eq!(c.list.len(), 7);
        assert_eq!(c.list[0].pillar, Some(Pillar::Farm));
        assert_eq!(c.list[5].pillar, None);
        assert_eq!(
            c.list[4].rule,
            Rule::Best {
                fact: "teamGold20".into(),
                sign: -1.0,
                win: true
            }
        );
    }

    #[test]
    fn rules_count_only_what_the_game_has() {
        let c = fixture();
        let rule = |id: &str| &c.list.iter().find(|d| d.id == id).unwrap().rule;
        let mut f = Facts {
            cs10: Some(65.0),
            deaths15: 0,
            epics_near: 2,
            team_gold20: Some(-3000.0),
            win: true,
            ..Default::default()
        };
        assert_eq!(rule("cs10").next(70.0, &row(&f), 0.0), 70.0);
        assert_eq!(rule("cs10").next(60.0, &row(&f), 0.0), 65.0);
        assert_eq!(rule("cleanLane").next(4.0, &row(&f), 0.0), 5.0);
        assert_eq!(rule("epic").next(4.0, &row(&f), 0.0), 6.0);
        assert_eq!(rule("comeback").next(0.0, &row(&f), 0.0), 3000.0);
        assert_eq!(rule("firstBlood").next(1.0, &row(&f), 0.0), 1.0);
        assert_eq!(rule("streak").next(1.0, &row(&f), 4.0), 4.0);
        // Sem o CS aos 10 (partida curta) nada muda; derrota não vale para a virada.
        f.cs10 = None;
        f.win = false;
        assert_eq!(rule("cs10").next(60.0, &row(&f), 0.0), 60.0);
        assert_eq!(rule("comeback").next(0.0, &row(&f), 0.0), 0.0);
    }

    #[test]
    fn unknown_parts_drop_only_that_achievement() {
        let ok = json!({ "id": "ok", "pillar": "farm", "steps": [1, 2, 3], "live": false, "format": "int",
                         "rule": { "kind": "best", "fact": "cs10" }, "text": text("Ok") });
        let with = |k: &str, v: Value| {
            let mut x = ok.clone();
            x["id"] = json!(format!("x{}", k.replace('.', "")));
            match k.split_once('.') {
                Some((a, b)) => x[a][b] = v,
                None => x[k] = v,
            }
            x
        };
        let v = json!({ "format": FORMAT, "achievements": [
            ok,
            with("rule.fact", json!("enemyUltimate")),
            with("rule.kind", json!("average")),
            with("pillar", json!("trading")),
            with("format", json!("stars")),
            with("steps", json!([3, 2, 1])),
            with("steps", json!([0, 1, 2])),
            with("id", json!("bad id")),
            with("text", json!({ "pt_BR": { "name": "Só português", "desc": "{n}" } })),
            with("rule.sign", json!(2)),
            { "id": "ok", "pillar": null, "steps": [1, 2, 3], "live": false, "format": "int",
              "rule": { "kind": "streak" }, "text": text("Repeated") },
        ]});
        let c = Catalog::parse(v.to_string().as_bytes()).unwrap();
        assert_eq!(c.list.iter().map(|d| &d.id[..]).collect::<Vec<_>>(), ["ok"]);
    }

    #[test]
    fn texts_are_short_plain_and_carry_the_value() {
        let v = json!({ "format": FORMAT, "achievements": [{
            "id": "a", "pillar": null, "steps": [1, 2, 3], "live": false, "format": "int",
            "rule": { "kind": "streak" },
            "text": {
                "en": { "name": "Fine", "desc": "{n} games", "desc_few": "{n}", "extra": "x" },
                "pt_BR": { "name": "<b>bad</b>", "desc": "{n} partidas" },
                "fr": { "name": "Lien", "desc": "{n} sur https://example.com" },
                "xx": { "name": "Language?", "desc": "{n}" },
                "de": { "name": "Ohne Zahl", "desc": "Spiele" },
            }
        }]});
        let c = Catalog::parse(v.to_string().as_bytes()).unwrap();
        let t = &c.list[0].text;
        assert_eq!(t.keys().collect::<Vec<_>>(), ["en"]);
        assert_eq!(
            t["en"].keys().collect::<Vec<_>>(),
            ["desc", "desc_few", "name"]
        );
    }

    #[test]
    fn a_bad_file_keeps_the_previous_catalog() {
        for bad in [
            json!({ "format": "lobby-companion-achievements/2", "achievements": [] }).to_string(),
            json!({ "format": FORMAT, "achievements": [] }).to_string(),
            "not json".to_string(),
            format!(
                "{{\"format\":\"{FORMAT}\",\"x\":\"{}\"}}",
                "a".repeat(MAX_BYTES)
            ),
        ] {
            assert!(Catalog::parse(bad.as_bytes()).is_err());
        }
        let tmp = crate::testing::TempDir::new("achievements");
        let dir = tmp.join("official");
        let good = fixture_bytes();
        assert!(adopt(&dir, &good).unwrap());
        assert!(!adopt(&dir, &good).unwrap());
        assert!(adopt(&dir, b"{}").is_err());
        assert_eq!(std::fs::read(saved(&dir)).unwrap(), good);
    }

    fn fixture_bytes() -> Vec<u8> {
        json!({ "format": FORMAT, "achievements": [{
            "id": "a", "pillar": null, "steps": [1, 2, 3], "live": false, "format": "int",
            "rule": { "kind": "streak" }, "text": text("A")
        }]})
        .to_string()
        .into_bytes()
    }

    #[test]
    fn the_embedded_copy_is_read_whole() {
        // Só com a cópia baixada (`npm run build`/`dev`); no `cargo test` do CI ela é `{}`.
        if EMBEDDED.trim() != "{}" {
            let c = Catalog::parse(EMBEDDED.as_bytes()).unwrap();
            let raw: Value = serde_json::from_str(EMBEDDED).unwrap();
            assert_eq!(c.list.len(), raw["achievements"].as_array().unwrap().len());
        }
    }

    #[test]
    fn facts_have_the_names_the_catalog_uses() {
        // A mesma lista do `scripts/check.mjs` e do README do repositório de conquistas: fato novo
        // entra aqui primeiro, depois lá.
        let mut got: Vec<String> = known_facts().into_iter().collect();
        got.sort();
        let mut want = [
            "csMin",
            "cs10",
            "csDiff10",
            "goldDiff15",
            "visionMin",
            "controlWards",
            "wardsKilled",
            "teamEpics",
            "epicsNear",
            "dragonsNear",
            "kp",
            "kp14",
            "goldMid",
            "deaths",
            "deaths15",
            "deathsLate",
            "takedowns10",
            "takedowns15",
            "caught",
            "firstBlood",
            "multi",
            "teamGold20",
            "win",
        ];
        want.sort_unstable();
        assert_eq!(got, want);
        // A lista das mortes (`deathsLog`), a regra do foco, a versão e o que a análise guarda para
        // o "Seu plano" não são fatos de conquista, nem quando existem.
        let f = Facts {
            deaths_log: Some(vec![]),
            focus: Some("greedy".into()),
            lost_phase: Some(crate::review::GamePhase::Mid),
            missed_fights: Some(2),
            missed_objectives: Some(1),
            rule: Some("greedy".into()),
            rule_kept: Some(true),
            v: crate::progress::FACTS_V,
            ..Default::default()
        };
        for k in [
            "deathsLog",
            "focus",
            "lostPhase",
            "missedFights",
            "missedObjectives",
            "rule",
            "ruleKept",
            "v",
        ] {
            assert!(!row(&f).contains_key(k), "{k}");
        }
        assert_eq!(row(&f).len(), want.len());
    }
}
