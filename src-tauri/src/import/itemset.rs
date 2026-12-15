//! Conjunto de itens com o WR de cada item no título do bloco (é o que aparece na loja).
//!
//! O PUT de `/lol-item-sets/v1/item-sets/{summonerId}/sets` substitui TODOS os conjuntos:
//! lemos, trocamos só os nossos (uid `lc-`/título `LC:`) e regravamos o resto intacto.

use crate::assets::Assets;
use crate::fit::Style;
use crate::i18n::Lang;
use crate::lcu::Lcu;
use crate::lola::model::{Build, Combo, ItemStat};
use crate::metric::{self, Metric};
use serde_json::{Value, json};
use std::collections::HashMap;

pub const UID_PREFIX: &str = "lc-";
pub const TITLE_PREFIX: &str = "LC:";
const SR_MAP: i64 = 11;
const ARAM_MAP: i64 = 12;
const CONSUMABLES: &[i64] = &[2055, 2003]; // Sentinela de Controle, Poção de Vida
const ARAM_CONSUMABLES: &[i64] = &[2003]; // sem sentinelas no ARAM
/// Categorias do cliente que não são item de build (poções, sentinelas, berloques, itens de selva).
const NOT_BUILD: &[&str] = &["Consumable", "Trinket", "Jungle"];
/// Quantos itens entram na primeira volta e nos situacionais.
const EXTRA_ITEMS: usize = 4;

/// `0.84` → `"+0,8"`, `-0.4` → `"-0.4"` (uma casa, separador decimal do idioma; hífen comum,
/// que a loja mostra bem).
fn pp(lang: Lang, x: f64) -> String {
    let r = (x * 10.0).round() / 10.0;
    let sign = if r < 0.0 { "-" } else { "+" };
    format!("{sign}{:.1}", r.abs()).replace('.', &lang.t("fmt.decimal"))
}

/// WPA (pp) de cada item de uma lista do build (`metric::list_wpa`).
fn item_wpa(list: &[ItemStat], champ_wr: f64, one_per_game: bool) -> HashMap<i64, f64> {
    let rows: Vec<(f64, f64, u64)> = list.iter().map(|i| (i.wr, i.pr, i.n)).collect();
    list.iter()
        .map(|i| i.id)
        .zip(metric::list_wpa(&rows, champ_wr, one_per_game))
        .collect()
}

/// WPA (pp) de cada combinação (inícios, núcleos), na ordem da lista: uma por partida.
fn combo_wpa(list: &[Combo], champ_wr: f64) -> Vec<f64> {
    let rows: Vec<(f64, f64, u64)> = list.iter().map(|c| (c.wr, c.pr, c.n)).collect();
    metric::list_wpa(&rows, champ_wr, true)
}

/// Texto do título do bloco: `WR 53,5% / 53,2%` ou `+0,8 / -0,4 pp` (unidade traduzida).
fn tag(lang: Lang, metric: Metric, values: &[(f64, f64)]) -> String {
    match metric {
        Metric::Wr => {
            let v: Vec<String> = values.iter().map(|(wr, _)| lang.pct(*wr)).collect();
            format!("WR {}", v.join(" / "))
        }
        Metric::Wpa => {
            let v: Vec<String> = values.iter().map(|(_, w)| pp(lang, *w)).collect();
            format!("{} {}", v.join(" / "), lang.t("metric.pp"))
        }
    }
}

fn item(id: i64, count: u32) -> Value {
    json!({"id": id.to_string(), "count": count})
}

/// Bloco da loja: título e itens.
fn block(title: String, items: Vec<Value>) -> Value {
    json!({
        "type": title,
        "hideIfSummonerSpell": "",
        "showIfSummonerSpell": "",
        "items": items,
    })
}

/// A build escolhida: o núcleo (o mais jogado, ou o que o jogador escolheu na janela) e o que
/// combina com ele (`Build::core_fit`). Calculada uma vez por importação: dela saem o conjunto de
/// itens ([`item_set`]) e as ordens de compra do lembrete ([`Plan::paths`]).
pub struct Plan<'a> {
    build: &'a Build,
    assets: &'a Assets,
    min_games: u64,
    core: Option<(&'a Combo, Vec<i64>)>,
    fit: &'a [i64],
    off: &'a [i64],
}

impl<'a> Plan<'a> {
    /// `choice` = ids do núcleo escolhido na janela; fora da lista (outro build, amostra
    /// pequena), vale o mais jogado.
    pub fn new(
        build: &'a Build,
        assets: &'a Assets,
        min_games: u64,
        choice: Option<&[String]>,
    ) -> Self {
        let sets = core_sets(build, assets, min_games);
        let chosen = choice
            .and_then(|ids| sets.iter().position(|(_, c, _)| c.ids == ids))
            .unwrap_or(0);
        let (core, f) = match sets.into_iter().nth(chosen) {
            None => (None, None),
            Some((k, combo, ids)) => (Some((combo, ids)), build.core_fit.get(k)),
        };
        Self {
            build,
            assets,
            min_games,
            core,
            fit: f.map_or(&[], |f| &f.fit),
            off: f.map_or(&[], |f| &f.off),
        }
    }

    /// Ordem de compra desta build ([`build_path`]).
    pub fn path(&self) -> Vec<i64> {
        build_path(self.build, self.assets, self.min_games, self)
    }

    /// Ordens de compra das duas builds do conjunto de itens, para o lembrete do overlay: esta e a
    /// "Outra build" (vazia se não houver). Na partida, o lembrete segue a que você está comprando.
    pub fn paths(&self) -> (Vec<i64>, Vec<i64>) {
        let (build, assets, min_games) = (self.build, self.assets, self.min_games);
        let alt = other_core(build, assets, min_games, self)
            .map(|(c, _, _)| Plan::new(build, assets, min_games, Some(&c.ids)).path())
            .unwrap_or_default();
        (self.path(), alt)
    }

    /// 0 = combina com o núcleo, 1 = neutro, 2 = de outra build.
    fn rank(&self, id: i64) -> u8 {
        if self.fit.contains(&id) {
            0
        } else if self.off.contains(&id) {
            2
        } else {
            1
        }
    }

    fn is_off(&self, id: i64) -> bool {
        self.rank(id) == 2
    }
}

/// Até 3 itens com amostra mínima, os que combinam com o núcleo na frente e sem os de outra build
/// (se só sobram esses, o mais jogado; se nenhum alcança a amostra, o mais jogado).
fn pick_items<'a>(
    list: &'a [ItemStat],
    assets: &Assets,
    min_games: u64,
    plan: &Plan,
) -> Vec<&'a ItemStat> {
    let known = || list.iter().filter(|i| assets.items.contains_key(&i.id));
    let mut pool: Vec<&ItemStat> = known().filter(|i| i.n >= min_games).collect();
    if pool.is_empty() {
        return known().take(1).collect();
    }
    pool.sort_by_key(|i| plan.rank(i.id));
    let out: Vec<&ItemStat> = pool
        .iter()
        .copied()
        .filter(|i| !plan.is_off(i.id))
        .take(3)
        .collect();
    if out.is_empty() {
        known().filter(|i| i.n >= min_games).take(1).collect()
    } else {
        out
    }
}

/// Item conhecido do cliente que faz parte de uma build (nada de poção, sentinela, berloque).
fn is_build_item(assets: &Assets, id: i64) -> bool {
    assets.items.contains_key(&id) && !NOT_BUILD.iter().any(|c| assets.item_has(id, c))
}

/// Núcleos (3 itens com botas, ordem de compra) com amostra mínima, só com itens conhecidos, com
/// a posição em `build.core`. Mesma regra na janela (`coreSets` em `api.ts`).
fn core_sets<'a>(
    build: &'a Build,
    assets: &Assets,
    min_games: u64,
) -> Vec<(usize, &'a Combo, Vec<i64>)> {
    build
        .core
        .iter()
        .enumerate()
        .filter(|(_, c)| c.n >= min_games)
        .filter_map(|(k, c)| {
            let ids: Vec<i64> = c
                .ids
                .iter()
                .filter_map(|s| s.parse().ok())
                .filter(|id| assets.items.contains_key(id))
                .collect();
            (!ids.is_empty()).then_some((k, c, ids))
        })
        .collect()
}

/// Ordem de compra do build importado, para o lembrete do overlay: o núcleo escolhido (3 itens
/// com botas) e depois, de cada posição da build (`item1..item5`), o primeiro que ainda não entrou
/// (os que combinam com o núcleo na frente), até 6. Sem núcleo, as botas mais jogadas entram
/// depois do primeiro item.
fn build_path(build: &Build, assets: &Assets, min_games: u64, plan: &Plan) -> Vec<i64> {
    let mut path: Vec<i64> = plan
        .core
        .as_ref()
        .map(|(_, ids)| ids.clone())
        .unwrap_or_default();
    let has_boots = |p: &[i64]| p.iter().any(|id| assets.item_has(*id, "Boots"));
    for slot in &build.slots {
        if path.len() >= 6 {
            break;
        }
        if let Some(i) = pick_items(slot, assets, min_games, plan)
            .into_iter()
            .find(|i| !path.contains(&i.id) && is_build_item(assets, i.id))
        {
            path.push(i.id);
        }
        if path.len() == 1
            && !has_boots(&path)
            && let Some(b) = pick_items(&build.boots, assets, min_games, plan).first()
        {
            path.push(b.id);
        }
    }
    path.truncate(6);
    path
}

/// Primeira volta: os itens de `earlyItem` mais comprados com amostra mínima, sem consumíveis,
/// berloques e o que já está nos inícios. Mesma regra na janela (`firstBack` em `api.ts`).
fn first_back<'a>(build: &'a Build, assets: &Assets, min_games: u64) -> Vec<&'a ItemStat> {
    let starts: Vec<i64> = build
        .start_sets
        .iter()
        .take(2)
        .flat_map(|s| s.ids.iter().filter_map(|x| x.parse().ok()))
        .collect();
    build
        .early_items
        .iter()
        .filter(|i| i.n >= min_games && !starts.contains(&i.id) && is_build_item(assets, i.id))
        .take(EXTRA_ITEMS)
        .collect()
}

/// Situacionais: fora dos escolhidos dos slots, das botas e do núcleo (botas ficam de fora: já
/// têm bloco próprio), sem consumíveis e sem itens de outra build (`Plan`).
/// - WR: os de `winningItem` com amostra mínima, pelo WR encolhido pela amostra
///   (`metric::shrunk_prob`, a partir do WR do campeão);
/// - WPA: os de maior WPA contra o WR do campeão (a amostra pequena já pesa pouco, sem corte),
///   só os positivos.
///
/// Mesma regra na janela (`situationalItems` em `api.ts`).
fn situational<'a>(
    build: &'a Build,
    assets: &Assets,
    min_games: u64,
    metric: Metric,
    plan: &Plan,
) -> Vec<&'a ItemStat> {
    let mut usual: Vec<i64> = build
        .slots
        .iter()
        .chain(std::iter::once(&build.boots))
        .flat_map(|slot| pick_items(slot, assets, min_games, plan))
        .map(|i| i.id)
        .collect();
    if let Some((_, ids)) = &plan.core {
        usual.extend(ids);
    }
    let open = |i: &&ItemStat| {
        !usual.contains(&i.id)
            && is_build_item(assets, i.id)
            && !assets.item_has(i.id, "Boots")
            && !plan.is_off(i.id)
    };
    match metric {
        // Pelo WR encolhido pela amostra (a partir do WR do campeão): um 75% em 30 partidas
        // não passa na frente de um 56% em milhares.
        Metric::Wr => {
            let s = |i: &ItemStat| metric::shrunk_prob(build.wr, i.wr, i.n);
            let mut c: Vec<&ItemStat> = build
                .winning_items
                .iter()
                .filter(|i| i.n >= min_games)
                .filter(open)
                .collect();
            c.sort_by(|a, b| s(b).total_cmp(&s(a)).then(a.id.cmp(&b.id)));
            c.truncate(EXTRA_ITEMS);
            c
        }
        Metric::Wpa => {
            let score = item_wpa(&build.winning_items, build.wr, false);
            let s = |i: &ItemStat| score.get(&i.id).copied().unwrap_or(0.0);
            let mut c: Vec<&ItemStat> = build
                .winning_items
                .iter()
                .filter(open)
                .filter(|i| s(i) > 0.0)
                .collect();
            c.sort_by(|a, b| s(b).total_cmp(&s(a)).then(a.id.cmp(&b.id)));
            c.truncate(EXTRA_ITEMS);
            c
        }
    }
}

/// Bloco com o WR (ou o WPA de `scores`) de cada item, na mesma ordem dos ícones.
fn wr_block(
    lang: Lang,
    label: &str,
    items: &[&ItemStat],
    scores: &HashMap<i64, f64>,
    metric: Metric,
) -> Option<Value> {
    if items.is_empty() {
        return None;
    }
    let values: Vec<(f64, f64)> = items
        .iter()
        .map(|i| (i.wr, scores.get(&i.id).copied().unwrap_or(0.0)))
        .collect();
    Some(block(
        format!("{label} · {}", tag(lang, metric, &values)),
        items.iter().map(|i| item(i.id, 1)).collect(),
    ))
}

/// O que o conjunto mostra além da build: o campeão, o rótulo (lane ou confronto) no título, o
/// idioma dos blocos e a métrica dos números.
#[derive(Clone, Copy)]
pub struct SetInfo<'a> {
    pub champion_id: i64,
    pub champion_name: &'a str,
    pub lane_label: &'a str,
    pub lang: Lang,
    pub metric: Metric,
}

/// O conjunto de itens da build `plan`.
pub fn item_set(plan: &Plan, info: &SetInfo) -> Value {
    let (build, assets, min_games) = (plan.build, plan.assets, plan.min_games);
    let SetInfo {
        champion_id,
        champion_name,
        lane_label,
        lang,
        metric,
    } = *info;
    let mut blocks: Vec<Value> = Vec::new();
    let champ = build.wr;
    let use_wpa = metric == Metric::Wpa;
    // Em WR o título não usa o WPA: nada a calcular.
    let combos = |list: &[Combo]| {
        if use_wpa {
            combo_wpa(list, champ)
        } else {
            vec![0.0; list.len()]
        }
    };
    let items = |list: &[ItemStat], one_per_game: bool| {
        if use_wpa {
            item_wpa(list, champ, one_per_game)
        } else {
            HashMap::new()
        }
    };
    // Inícios: o mais jogado e uma alternativa, essa só com a amostra mínima do build.
    for (i, (start, wpa)) in build
        .start_sets
        .iter()
        .zip(combos(&build.start_sets))
        .filter(|(s, _)| s.n >= 1)
        .take(2)
        .enumerate()
        .filter(|(i, (s, _))| *i == 0 || s.n >= min_games)
    {
        let mut counts: Vec<(i64, u32)> = Vec::new();
        for id in start.ids.iter().filter_map(|s| s.parse::<i64>().ok()) {
            if !assets.items.contains_key(&id) {
                continue;
            }
            match counts.iter_mut().find(|(x, _)| *x == id) {
                Some((_, c)) => *c += 1,
                None => counts.push((id, 1)),
            }
        }
        if counts.is_empty() {
            continue;
        }
        let label = lang.t(if i == 0 {
            "itemset.start"
        } else {
            "itemset.startAlt"
        });
        blocks.push(block(
            format!("{label} · {}", tag(lang, metric, &[(start.wr, wpa)])),
            counts.iter().map(|(id, c)| item(*id, *c)).collect(),
        ));
    }
    // Núcleo logo depois dos inícios: o mais jogado ou o escolhido na janela, com o estilo.
    let core_wpa = |core: &Combo| {
        build
            .core
            .iter()
            .position(|c| c.ids == core.ids)
            .and_then(|k| combos(&build.core).get(k).copied())
            .unwrap_or(0.0)
    };
    let chosen_style = plan.core.as_ref().and_then(|(c, _)| core_style(build, c));
    if let Some((core, ids)) = &plan.core {
        let name = match chosen_style {
            Some(st) => format!("{} · {}", lang.t("itemset.core"), style_name(lang, st)),
            None => lang.t("itemset.core"),
        };
        blocks.push(block(
            format!(
                "{name} · {}",
                tag(lang, metric, &[(core.wr, core_wpa(core))])
            ),
            ids.iter().map(|id| item(*id, 1)).collect(),
        ));
    }
    // Primeira volta e situacionais: vários por partida, contra o WR do campeão; botas e
    // posições: contra o item típico da posição.
    blocks.extend(wr_block(
        lang,
        &lang.t("itemset.firstBack"),
        &first_back(build, assets, min_games),
        &items(&build.early_items, false),
        metric,
    ));
    blocks.extend(wr_block(
        lang,
        &lang.t("itemset.boots"),
        &pick_items(&build.boots, assets, min_games, plan),
        &items(&build.boots, true),
        metric,
    ));
    for (i, slot) in build.slots.iter().enumerate() {
        blocks.extend(wr_block(
            lang,
            &lang.tf("itemset.itemN", &[("n", &(i + 1))]),
            &pick_items(slot, assets, min_games, plan),
            &items(slot, true),
            metric,
        ));
    }
    blocks.extend(wr_block(
        lang,
        &lang.t("itemset.situational"),
        &situational(build, assets, min_games, metric, plan),
        &items(&build.winning_items, false),
        metric,
    ));
    // A outra build (o núcleo mais jogado de outro estilo), para quem muda de ideia na partida.
    if let Some((core, ids, st)) = other_core(build, assets, min_games, plan) {
        let name = lang.tf("itemset.otherBuild", &[("style", &style_name(lang, st))]);
        blocks.push(block(
            format!(
                "{name} · {}",
                tag(lang, metric, &[(core.wr, core_wpa(core))])
            ),
            ids.iter().map(|id| item(*id, 1)).collect(),
        ));
    }
    let (map, consumables) = if build.aram {
        (ARAM_MAP, ARAM_CONSUMABLES)
    } else {
        (SR_MAP, CONSUMABLES)
    };
    let cons: Vec<Value> = consumables
        .iter()
        .filter(|id| assets.items.contains_key(id))
        .map(|id| item(*id, 1))
        .collect();
    if !cons.is_empty() {
        blocks.push(block(lang.t("itemset.consumables"), cons));
    }
    let patch = if build.patch.is_empty() {
        String::new()
    } else {
        format!(" · {}", build.patch)
    };
    json!({
        "uid": format!("{UID_PREFIX}{champion_id}"),
        "title": format!("{TITLE_PREFIX} {champion_name} {lane_label}{patch}"),
        "mode": "any",
        "map": "any",
        "type": "custom",
        "sortrank": 0,
        "startedFrom": "blank",
        "associatedChampions": [champion_id],
        "associatedMaps": [map],
        "preferredItemSlots": [],
        "blocks": blocks,
    })
}

/// Estilo de um núcleo do build (`Build::core_fit`).
fn core_style(build: &Build, core: &Combo) -> Option<Style> {
    build
        .core
        .iter()
        .position(|c| c.ids == core.ids)
        .and_then(|k| build.core_fit.get(k))
        .and_then(|f| f.style)
}

/// A outra build do conjunto de itens: o núcleo mais jogado de um estilo diferente do escolhido
/// (só quando o escolhido tem estilo).
fn other_core<'a>(
    build: &'a Build,
    assets: &Assets,
    min_games: u64,
    plan: &Plan,
) -> Option<(&'a Combo, Vec<i64>, Style)> {
    let chosen = plan.core.as_ref().and_then(|(c, _)| core_style(build, c))?;
    core_sets(build, assets, min_games)
        .into_iter()
        .find_map(|(_, c, ids)| {
            let st = core_style(build, c).filter(|s| *s != chosen)?;
            Some((c, ids, st))
        })
}

/// Atalho dos testes: o conjunto da build `choice` ([`Plan::new`] + [`item_set`]).
#[cfg(test)]
#[allow(clippy::too_many_arguments)]
fn build_item_set(
    build: &Build,
    champion_id: i64,
    champion_name: &str,
    lane_label: &str,
    assets: &Assets,
    min_games: u64,
    lang: Lang,
    metric: Metric,
    choice: Option<&[String]>,
) -> Value {
    let info = SetInfo {
        champion_id,
        champion_name,
        lane_label,
        lang,
        metric,
    };
    item_set(&Plan::new(build, assets, min_games, choice), &info)
}

/// Atalho dos testes: as duas ordens de compra da build `choice` ([`Plan::paths`]).
#[cfg(test)]
fn build_paths(
    build: &Build,
    assets: &Assets,
    min_games: u64,
    choice: Option<&[String]>,
) -> (Vec<i64>, Vec<i64>) {
    Plan::new(build, assets, min_games, choice).paths()
}

/// Nome do estilo da build no idioma (título dos blocos).
fn style_name(lang: Lang, style: Style) -> String {
    lang.t(match style {
        Style::Ap => "itemset.style.ap",
        Style::Attack => "itemset.style.attack",
        Style::Ad => "itemset.style.ad",
        Style::Tank => "itemset.style.tank",
        Style::Enchanter => "itemset.style.enchanter",
    })
}

fn is_ours(set: &Value) -> bool {
    set.get("uid")
        .and_then(Value::as_str)
        .is_some_and(|u| u.starts_with(UID_PREFIX))
        || set
            .get("title")
            .and_then(Value::as_str)
            .is_some_and(|t| t.starts_with(TITLE_PREFIX))
}

/// Corpo do PUT: conjuntos do usuário intactos + o nosso novo (os nossos antigos saem).
pub fn merge(existing: &Value, new_set: Value, now_ms: u64) -> Value {
    let mut sets: Vec<Value> = existing
        .get("itemSets")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|s| !is_ours(s))
        .cloned()
        .collect();
    sets.push(new_set);
    json!({
        "accountId": existing.get("accountId").cloned().unwrap_or(json!(0)),
        "itemSets": sets,
        "timestamp": now_ms,
    })
}

pub async fn apply(lcu: &Lcu, new_set: Value) -> Result<String, String> {
    let me = lcu.get("/lol-summoner/v1/current-summoner").await?;
    let sid = me
        .get("summonerId")
        .and_then(Value::as_u64)
        .ok_or_else(|| crate::t!("items.noSummoner"))?;
    let path = format!("/lol-item-sets/v1/item-sets/{sid}/sets");
    let existing = lcu.get(&path).await?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let n_blocks = new_set
        .get("blocks")
        .and_then(Value::as_array)
        .map_or(0, |b| b.len());
    lcu.put(&path, &merge(&existing, new_set, now)).await?;
    Ok(crate::t!("items.saved", count = n_blocks))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::sample_assets;
    use crate::fit::CoreFit;
    use crate::lola::model::{parse_build_full, tests::fixture};

    const PT: Lang = Lang { locale: "pt_BR" };

    #[test]
    fn build_path_follows_the_core_then_the_slots() {
        let b = parse_build_full(&fixture()).unwrap();
        let a = sample_assets();
        let path = build_path(&b, &a, 200, &Plan::new(&b, &a, 200, None));
        assert!(!path.is_empty() && path.len() <= 6, "{path:?}");
        let mut uniq = path.clone();
        uniq.sort_unstable();
        uniq.dedup();
        assert_eq!(uniq.len(), path.len(), "sem repetir: {path:?}");
        if let Some((_, core)) = Plan::new(&b, &a, 200, None).core {
            assert_eq!(&path[..core.len()], core.as_slice());
        }
        assert!(path.iter().all(|id| a.items.contains_key(id)));
    }

    #[test]
    fn block_titles_follow_the_language() {
        let b = parse_build_full(&fixture()).unwrap();
        let en = Lang { locale: "en_US" };
        let set = build_item_set(
            &b,
            31,
            "Cho'Gath",
            "Jungle",
            &sample_assets(),
            200,
            en,
            Metric::Wr,
            None,
        );
        let titles: Vec<&str> = set["blocks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| b["type"].as_str().unwrap())
            .collect();
        assert_eq!(titles[0], "Start · WR 51.8%");
        assert!(titles.contains(&"Item 1 · WR 53.5% / 53.2%"));
        assert!(titles.contains(&"Consumables"));
        // O prefixo técnico não muda com o idioma: é por ele que achamos o nosso conjunto.
        assert_eq!(set["title"], "LC: Cho'Gath Jungle · 16.23");
        assert_eq!(set["uid"], "lc-31");
    }

    #[test]
    fn aram_set_goes_to_the_aram_map() {
        let mut v = fixture();
        v["header"]["queue"] = json!(450);
        let b = parse_build_full(&v).unwrap();
        let set = build_item_set(
            &b,
            31,
            "Cho'Gath",
            "ARAM",
            &sample_assets(),
            200,
            PT,
            Metric::Wr,
            None,
        );
        assert_eq!(set["associatedMaps"], json!([12]));
        assert_eq!(set["title"], "LC: Cho'Gath ARAM · 16.23");
        let text = set.to_string();
        assert!(!text.contains("2055"), "sem sentinela de controle no ARAM");
    }

    #[test]
    fn builds_blocks_with_wr() {
        let b = parse_build_full(&fixture()).unwrap();
        let set = build_item_set(
            &b,
            31,
            "Cho'Gath",
            "Selva",
            &sample_assets(),
            200,
            PT,
            Metric::Wr,
            None,
        );
        assert_eq!(set["uid"], "lc-31");
        assert_eq!(set["title"], "LC: Cho'Gath Selva · 16.23");
        assert_eq!(set["associatedMaps"], json!([11]));
        let blocks = set["blocks"].as_array().unwrap();
        let titles: Vec<&str> = blocks.iter().map(|b| b["type"].as_str().unwrap()).collect();
        assert_eq!(titles[0], "Início · WR 51,8%");
        assert_eq!(
            blocks[0]["items"],
            json!([{"id": "1102", "count": 1}, {"id": "2003", "count": 1}])
        );
        // botas: 9999 não existe no cliente; 3111 não existe no sample → só 3009
        assert!(titles.contains(&"Botas · WR 55,4%"));
        // 1º item: 3084 (9100 partidas) antes de 3152; 6664 abaixo do mínimo e desconhecido
        assert!(titles.contains(&"1º item · WR 53,5% / 53,2%"));
        assert!(titles.contains(&"Consumíveis"));
    }

    #[test]
    fn core_first_back_and_situational_blocks() {
        let b = parse_build_full(&fixture()).unwrap();
        let assets = sample_assets();
        let set = build_item_set(
            &b,
            31,
            "Cho'Gath",
            "Selva",
            &assets,
            200,
            PT,
            Metric::Wr,
            None,
        );
        let blocks = set["blocks"].as_array().unwrap();
        let titles: Vec<&str> = blocks.iter().map(|b| b["type"].as_str().unwrap()).collect();
        // ordem: inícios, núcleo, primeira volta, botas, itens, situacionais, consumíveis
        assert_eq!(
            titles,
            vec![
                "Início · WR 51,8%",
                "Início alt. · WR 53,6%",
                "Núcleo · WR 57,1%",
                "Primeira volta · WR 54,0% / 54,5% / 58,0%",
                "Botas · WR 55,4%",
                "1º item · WR 53,5% / 53,2%",
                "2º item · WR 55,7%",
                "Situacionais · WR 61,0% / 58,0%",
                "Consumíveis",
            ]
        );
        // núcleo na ordem de compra (3068 › 3047 › 2502)
        assert_eq!(
            blocks[2]["items"],
            json!([{"id": "3068", "count": 1}, {"id": "3047", "count": 1}, {"id": "2502", "count": 1}])
        );
        // primeira volta: sem berloque (3340), sentinela (2055), pet (1102, também no início) e desconhecido
        let fb: Vec<i64> = first_back(&b, &assets, 200).iter().map(|i| i.id).collect();
        assert_eq!(fb, vec![1028, 1001, 3068]);
        // situacionais (por WR): 2003 consumível, 2525 abaixo do mínimo, 3009 botas,
        // 3742 já é o 2º item e 3152 o 1º → sobram 3075 e 3065
        let plan = Plan::new(&b, &assets, 200, None);
        let sit: Vec<i64> = situational(&b, &assets, 200, Metric::Wr, &plan)
            .iter()
            .map(|i| i.id)
            .collect();
        assert_eq!(sit, vec![3075, 3065]);
    }

    #[test]
    fn alternate_start_needs_min_games() {
        let mut b = parse_build_full(&fixture()).unwrap();
        let assets = sample_assets();
        let titles = |b: &Build, min: u64| -> Vec<String> {
            build_item_set(
                b,
                31,
                "Cho'Gath",
                "Selva",
                &assets,
                min,
                PT,
                Metric::Wr,
                None,
            )["blocks"]
                .as_array()
                .unwrap()
                .iter()
                .map(|x| x["type"].as_str().unwrap().to_string())
                .collect()
        };
        assert!(titles(&b, 200).iter().any(|t| t.starts_with("Início alt.")));
        b.start_sets[1].n = 150;
        let t = titles(&b, 200);
        assert!(!t.iter().any(|t| t.starts_with("Início alt.")), "{t:?}");
        // o mais jogado entra mesmo abaixo do corte (é o início de quase todo mundo)
        assert!(t[0].starts_with("Início ·"), "{t:?}");
        b.start_sets[0].n = 150;
        assert!(titles(&b, 200)[0].starts_with("Início ·"));
    }

    #[test]
    fn situational_by_wr_weighs_the_sample() {
        let mut b = parse_build_full(&fixture()).unwrap();
        let assets = sample_assets();
        let stat = |id: i64, wr: f64, n: u64| ItemStat { id, wr, pr: 1.0, n };
        // corte de confronto (10 partidas): 75% em 30 partidas vinha primeiro pelo WR cru
        b.winning_items = vec![
            stat(3075, 75.0, 30),
            stat(3065, 58.0, 5000),
            stat(2003, 57.0, 5000),
        ];
        let sit = |b: &Build| -> Vec<i64> {
            let plan = Plan::new(b, &assets, 10, None);
            situational(b, &assets, 10, Metric::Wr, &plan)
                .iter()
                .map(|i| i.id)
                .collect()
        };
        assert_eq!(sit(&b), vec![3065, 3075]);
        // com amostra de verdade, o WR alto volta para a frente
        b.winning_items[0].n = 20_000;
        assert_eq!(sit(&b), vec![3075, 3065]);
    }

    #[test]
    fn wpa_titles_and_situational() {
        let b = parse_build_full(&fixture()).unwrap();
        let assets = sample_assets();
        let set = build_item_set(
            &b,
            31,
            "Cho'Gath",
            "Selva",
            &assets,
            200,
            PT,
            Metric::Wpa,
            None,
        );
        let titles: Vec<String> = set["blocks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|b| b["type"].as_str().unwrap().to_string())
            .collect();
        // mesmos blocos e itens; o número é o WPA em pp contra o típico da posição
        let slot1 = item_wpa(&b.slots[0], b.wr, true);
        let want = format!(
            "1º item · {} / {} pp",
            pp(PT, slot1[&3084]),
            pp(PT, slot1[&3152])
        );
        assert!(titles.contains(&want), "{titles:?}");
        assert!(
            titles
                .iter()
                .all(|t| t == "Consumíveis" || t.ends_with(" pp"))
        );
        // situacionais: só WPA positivo, do maior para o menor, sem os de sempre e sem botas
        let plan = Plan::new(&b, &assets, 200, None);
        let sit = situational(&b, &assets, 200, Metric::Wpa, &plan);
        let score = item_wpa(&b.winning_items, b.wr, false);
        assert!(!sit.is_empty());
        assert!(sit.iter().all(|i| score[&i.id] > 0.0));
        assert!(sit.windows(2).all(|w| score[&w[0].id] >= score[&w[1].id]));
        assert!(sit.iter().all(|i| ![3152, 3742, 3009].contains(&i.id)));
        assert_eq!(pp(PT, -0.04), "+0,0");
        assert_eq!(pp(PT, -0.36), "-0,4");
    }

    #[test]
    fn core_needs_min_games() {
        let b = parse_build_full(&fixture()).unwrap();
        let assets = sample_assets();
        // 1300 partidas no núcleo mais jogado: com corte 2000 ele não entra
        assert!(Plan::new(&b, &assets, 2000, None).core.is_none());
        let (c, ids) = Plan::new(&b, &assets, 1000, None).core.unwrap();
        assert_eq!((c.n, ids), (1300, vec![3068, 3047, 2502]));
    }

    #[test]
    fn chosen_core_drives_the_set_and_the_path() {
        let mut b = parse_build_full(&fixture()).unwrap();
        let assets = sample_assets();
        // Núcleos do fixture: 3068_3047_2502 (1300), 3084_3009_3742 (500), 3068_3111_2502 (150).
        b.core_fit = vec![
            CoreFit {
                style: Some(Style::Ap),
                ..Default::default()
            },
            CoreFit {
                style: Some(Style::Tank),
                fit: vec![3742],
                off: vec![3152],
            },
        ];
        let choice: Vec<String> = ["3084", "3009", "3742"].map(String::from).into();
        let set = build_item_set(
            &b,
            31,
            "Cho'Gath",
            "Selva",
            &assets,
            200,
            PT,
            Metric::Wr,
            Some(&choice),
        );
        let blocks = set["blocks"].as_array().unwrap();
        let titles: Vec<&str> = blocks.iter().map(|b| b["type"].as_str().unwrap()).collect();
        assert!(titles.contains(&"Núcleo · Tanque · WR 55,0%"), "{titles:?}");
        // 3152 é de outra build: o 1º item fica só com o 3084
        assert!(titles.contains(&"1º item · WR 53,5%"), "{titles:?}");
        assert!(
            titles.contains(&"Outra build (AP) · WR 57,1%"),
            "{titles:?}"
        );
        let plan = Plan::new(&b, &assets, 200, Some(&choice));
        let path = build_path(&b, &assets, 200, &plan);
        assert_eq!(&path[..3], &[3084, 3009, 3742]);
        assert!(!path.contains(&3152));
        // As duas builds do conjunto, para o lembrete: a escolhida e a outra (núcleo de AP).
        let (main, alt) = build_paths(&b, &assets, 200, Some(&choice));
        assert_eq!(main, path);
        assert_eq!(&alt[..3], &[3068, 3047, 2502]);
        assert_eq!(
            build_paths(&b, &assets, 200, None).1[..3],
            [3084, 3009, 3742]
        );
        // Núcleo fora da lista (outro build): vale o mais jogado, sem "outra build".
        let other: Vec<String> = vec!["1".into()];
        let (c, _) = Plan::new(&b, &assets, 200, Some(&other)).core.unwrap();
        assert_eq!(c.n, 1300);
        // Abaixo do corte o escolhido não vale.
        assert_eq!(
            Plan::new(&b, &assets, 600, Some(&choice)).core.unwrap().0.n,
            1300
        );
    }

    #[test]
    fn merge_keeps_user_sets() {
        let existing = json!({"accountId": 99, "timestamp": 1, "itemSets": [
            {"uid": "abc", "title": "Meu conjunto"},
            {"uid": "lc-31", "title": "LC: Cho'Gath Selva"},
            {"uid": "zzz", "title": "LC: antigo sem uid nosso"}
        ]});
        let out = merge(&existing, json!({"uid": "lc-62", "title": "LC: Wukong"}), 5);
        let sets = out["itemSets"].as_array().unwrap();
        assert_eq!(sets.len(), 2);
        assert_eq!(sets[0]["title"], "Meu conjunto");
        assert_eq!(sets[1]["uid"], "lc-62");
        assert_eq!(out["accountId"], 99);
        assert_eq!(out["timestamp"], 5);
    }
}
