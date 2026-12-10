//! "Seu plano" na seleção (pedido do usuário em 2026-12-10): antes da partida, o que o **seu**
//! histórico diz, para não repetir os mesmos erros. Das suas partidas do Summoner's Rift guardadas no
//! `profile.json` com as mortes (`Facts::deaths_log`): os hábitos da análise (`review::habits`, as
//! mesmas regras e cortes) e os que você corrigiu, a janela de tempo e o lugar do mapa onde você
//! mais morre, o tipo de morte evitável mais comum e o seu V–D com o campeão na rota.
//!
//! Também a **regra ativa** (fase 3 do plano de análises, 2026-12-10): a regra que o app mostra antes
//! de uma partida (`active_rule`, a mesma da seleção, da inicial e do overlay) e se ela foi cumprida
//! (`kept`), pelas mesmas funções e cortes da análise. A revisão confere a regra, não o resultado.
//!
//! Só estatística sobre as suas partidas (nada de LLM, nada de outros jogadores, nada de nota,
//! ranking ou MMR). Funções puras: `career::history_plan` só junta o portão, a rota e o campeão.

use crate::game::{RIFT_MAP, Zone};
use crate::profile::Line;
use crate::progress::{DeathFact, FACTS_V, Facts};
use crate::review::{self, DeathKind, DeathTag, GamePhase, HABIT_GAMES, HABIT_RULES, Habit};
use crate::scout::LANES;
use serde::Serialize;

/// Partidas para haver plano e para ficar só na rota pedida: com menos, uma partida ruim sozinha
/// já vira "hábito" e a rota se mistura com as outras (a janela mostra a linha neutra).
pub const MIN_GAMES: usize = 5;
/// Mortes antes deste tempo (s) são da fase de rotas (o `EARLY` da análise).
const EARLY: i64 = 15 * 60;
/// Janela de risco: 2 min, andando de 30 s em 30 s. Mais curta pega poucas mortes; mais longa não
/// diz mais em que momento tomar cuidado.
const RISK_SPAN: i64 = 120;
const RISK_STEP: i64 = 30;
/// Só com mortes cedo o bastante para haver padrão, e a janela com pelo menos 3 delas e 25% do
/// total: o dobro do que teria cada janela com as mortes espalhadas (8 janelas de 2 min nos 15,
/// uns 12%). Com 40% (o corte de antes) nada aparecia nas partidas reais do usuário (2026-12-10:
/// 8 das 29 mortes cedo entre 11:30 e 13:30, 28%).
const RISK_MIN_EARLY: usize = 5;
const RISK_MIN: usize = 3;
const RISK_PCT: usize = 25;
/// Lugar do mapa: pelo menos 3 mortes e 25% delas, o dobro das zonas espalhadas (são 8, uns 12%
/// cada). Com 35% o rio de um caçador, 34 de 123 mortes (28%), não aparecia (2026-12-10).
const HOTSPOT_MIN: usize = 3;
const HOTSPOT_PCT: usize = 25;
/// Tipo de morte evitável mais comum **entre as evitáveis** (escaramuça, luta de time e execução
/// não entram): pelo menos 3 e 40% delas (são 3 tipos: espalhadas, uns 33%). Contra todas as mortes
/// quase nunca aparecia: num caçador, luta de time e escaramuça são 3/4 das mortes (2026-12-10).
const CAUSE_MIN: usize = 3;
const CAUSE_PCT: usize = 40;
/// Causa (etiqueta) mais comum das mortes: pelo menos 3 e 20% das mortes etiquetadas. São 6 causas
/// e uma morte pode ter várias ou nenhuma: nas 217 mortes do usuário (2026-12-10) cada causa ficou,
/// em média, em uns 15% delas, e a mais comum das 20 partidas na selva em 22% (com 25% o bloco não
/// aparecia). Calibrado com um jogador só.
const TAG_MIN: usize = 3;
const TAG_PCT: usize = 20;
/// Fase em que você perde: pelo menos 3 derrotas com a fase (`Facts::lost_phase`) e 40% delas (são
/// 3 fases: espalhadas, uns 33%). **Não calibrado** (2026-12-10).
const LOST_MIN: usize = 3;
const LOST_PCT: usize = 40;
/// "Cumprida em N das M": das partidas desde que a regra virou a ativa, no máximo estas.
const RULE_GAMES: usize = 10;
/// O suporte em `LANES` (a regra das detectoras não vale para ele, como na análise).
const SUPPORT: usize = 4;
/// As mortes que dava para evitar (`review::DeathKind`), na ordem de desempate.
const AVOIDABLE: [DeathKind; 3] = [DeathKind::Solo, DeathKind::Ganked, DeathKind::Caught];
/// Zonas na ordem de desempate (a da declaração de `Zone`).
const ZONES: [Zone; 8] = [
    Zone::Top,
    Zone::Middle,
    Zone::Bottom,
    Zone::River,
    Zone::AllyJungle,
    Zone::EnemyJungle,
    Zone::AllyBase,
    Zone::EnemyBase,
];

/// Um hábito da análise que se repete (`fixed` = era hábito nas 20 anteriores e não é mais; aí
/// `games`/`total` são os das partidas de agora).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlanHabit {
    pub id: &'static str,
    pub games: usize,
    pub total: usize,
    pub fixed: bool,
}

/// Uma parte das suas mortes: `n` de `total`.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlanShare<K> {
    pub key: K,
    pub n: usize,
    pub total: usize,
}

/// Onde se concentram as mortes antes dos 15 min: de `from` a `to` (s), `deaths` das `early`.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RiskWindow {
    pub from: i64,
    pub to: i64,
    pub deaths: usize,
    pub early: usize,
}

/// Você com o campeão (na rota do plano), em todas as partidas guardadas do Rift.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ChampionRecord {
    pub id: i64,
    pub games: usize,
    pub wins: usize,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct HistoryPlan {
    /// Rota das partidas usadas (`LANES`); `None` = todas.
    pub lane: Option<&'static str>,
    /// Partidas usadas (as mais novas com as mortes, até `HABIT_GAMES`) e as mortes nelas.
    pub games: usize,
    pub deaths: usize,
    pub habits: Vec<PlanHabit>,
    pub risk_window: Option<RiskWindow>,
    pub hotspot: Option<PlanShare<Zone>>,
    /// O tipo evitável mais comum, entre as evitáveis (`total` = elas).
    pub cause: Option<PlanShare<DeathKind>>,
    /// A causa (`DeathTag`) mais comum nas mortes das partidas usadas com as causas
    /// (`Facts::v` ≥ `FACTS_V`); `total` = as mortes dessas partidas.
    pub tag: Option<PlanShare<DeathTag>>,
    /// A regra ativa para a próxima partida (`active_rule`) e, das partidas seguidas mais novas em
    /// que ela já era a ativa (até `RULE_GAMES`), em quantas dava para conferir e em quantas foi
    /// cumprida.
    pub rule: Option<PlanRule>,
    /// A fase em que o ouro do time mais cai nas derrotas das partidas usadas (`total` = derrotas
    /// com a fase).
    pub lost_phase: Option<PlanShare<GamePhase>>,
    pub champion: Option<ChampionRecord>,
}

/// A regra ativa para a próxima partida e como ela foi nas últimas (`HistoryPlan::rule`).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlanRule {
    pub rule: &'static str,
    pub games: usize,
    pub kept: usize,
}

/// A regra de uma partida (`Review::rule`): a ativa antes dela, se foi cumprida e, das partidas desde
/// que ela virou a ativa (esta inclusive, até `RULE_GAMES`), em quantas dava para conferir (`games`)
/// e em quantas foi cumprida (`kept_games`).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RuleCheck {
    pub rule: &'static str,
    pub kept: bool,
    pub games: usize,
    pub kept_games: usize,
}

fn facts_of(l: &Line) -> Option<&Facts> {
    l.detail.as_ref()?.facts.as_ref()
}

fn deaths_of(l: &Line) -> Option<&[DeathFact]> {
    facts_of(l)?.deaths_log.as_deref()
}

/// A rota da partida em `LANES` (`None` fora do Rift ou desconhecida).
fn lane_of(l: &Line) -> Option<usize> {
    LANES.iter().position(|x| *x == l.lane)
}

/// Partida que conta: Rift, sem refeita.
fn counts(l: &Line) -> bool {
    l.map == RIFT_MAP && !l.remake
}

/// `n` é pelo menos `pct`% de `total`.
fn share(n: usize, total: usize, pct: usize) -> bool {
    n * 100 >= total * pct
}

/// O plano das suas partidas `lines` (da mais nova para a mais velha, como no `profile.json`), para
/// a rota `lane` (índice em `LANES`; `None` = desconhecida) e o campeão `champion` (0 = nenhum).
pub fn plan(lines: &[Line], lane: Option<usize>, champion: i64) -> HistoryPlan {
    let rule = next_rule(lines, lane);
    let (lane, chosen) = chosen(lines, lane);
    let recent = &chosen[..chosen.len().min(HABIT_GAMES)];
    let before = &chosen[recent.len()..];
    let deaths: Vec<&DeathFact> = recent
        .iter()
        .filter_map(|l| deaths_of(l))
        .flatten()
        .collect();
    let mut out = HistoryPlan {
        lane,
        games: recent.len(),
        deaths: deaths.len(),
        champion: champion_record(lines, lane, champion),
        rule,
        ..Default::default()
    };
    if recent.len() < MIN_GAMES {
        return out;
    }
    out.habits = habits(recent, before);
    out.risk_window = risk_window(&deaths);
    out.hotspot = most(&ZONES, &deaths, |d| d.zone, HOTSPOT_MIN, HOTSPOT_PCT);
    out.cause = cause(&deaths);
    out.tag = tag(recent);
    out.lost_phase = lost_phase(recent);
    out
}

/// A regra ativa para a próxima partida na rota `lane` (`active_rule` sobre todas as partidas
/// guardadas) e, das partidas seguidas mais novas em que ela já era a ativa (até `RULE_GAMES`), em
/// quantas dava para conferir e em quantas foi cumprida. A mesma no "Seu plano" (`HistoryPlan::rule`)
/// e na inicial (`Home::rule`, com a rota mais jogada).
pub fn next_rule(lines: &[Line], lane: Option<usize>) -> Option<PlanRule> {
    let rule = active_rule(lines, lane)?;
    let (games, kept) = record(lines, 0, rule);
    Some(PlanRule { rule, games, kept })
}

/// A rota (índice em `LANES`) da regra e do plano: a sua posição na seleção, senão a mais jogada nas
/// 20 últimas do Rift (`progress::main_lane`; a inicial, sem seleção, usa sempre esta).
pub fn rule_lane(position: Option<&str>, lines: &[Line]) -> Option<usize> {
    let main = crate::progress::main_lane(lines);
    crate::scout::lane_index(position.or(main.as_deref())?)
}

/// As partidas que o plano usa (as mais novas primeiro, até `2 × HABIT_GAMES`: as de agora e as
/// anteriores): do Rift, sem refeitas, com as mortes; só as da rota `lane` se ela tem `MIN_GAMES`,
/// senão todas (a rota vem `None`).
fn chosen(lines: &[Line], lane: Option<usize>) -> (Option<&'static str>, Vec<&Line>) {
    let usable = |l: &&Line| counts(l) && deaths_of(l).is_some();
    let wanted = lane.and_then(|i| LANES.get(i)).copied();
    let in_lane: Vec<&Line> = wanted.map_or_else(Vec::new, |name| {
        lines
            .iter()
            .filter(usable)
            .filter(|l| l.lane == name)
            .take(2 * HABIT_GAMES)
            .collect()
    });
    if in_lane.len() >= MIN_GAMES {
        (wanted, in_lane)
    } else {
        let all = lines.iter().filter(usable).take(2 * HABIT_GAMES).collect();
        (None, all)
    }
}

/// A fase mais comum (`Facts::lost_phase`) entre as derrotas de `recent` que têm o dado: pelo menos
/// `LOST_MIN` e `LOST_PCT`% delas; empate, a mais cedo.
fn lost_phase(recent: &[&Line]) -> Option<PlanShare<GamePhase>> {
    let phases: Vec<GamePhase> = recent
        .iter()
        .filter(|l| !l.win)
        .filter_map(|l| facts_of(l)?.lost_phase)
        .collect();
    let mut best: Option<(GamePhase, usize)> = None;
    for k in GamePhase::ALL {
        let n = phases.iter().filter(|p| **p == k).count();
        if best.is_none_or(|(_, b)| n > b) {
            best = Some((k, n));
        }
    }
    let (key, n) = best?;
    (n >= LOST_MIN && share(n, phases.len(), LOST_PCT)).then_some(PlanShare {
        key,
        n,
        total: phases.len(),
    })
}

/// A regra ativa antes de uma partida: a que o app mostra a quem vai jogar na rota `lane` (índice em
/// `LANES`; `None` = desconhecida), dadas as partidas `before` (as mais velhas que ela, da mais nova
/// para a mais velha, como no `profile.json`). É a mesma na seleção (`HistoryPlan::rule`), na
/// análise (`Review::rule`) e, na fase 4, na inicial e no overlay.
///
/// O hábito de agora mais frequente do "Seu plano" (`plan` com essas partidas e a rota: os hábitos
/// não corrigidos, do mais frequente para o menos; empate, a ordem de `review::HABIT_RULES`); sem
/// hábito, a regra de foco (`Facts::focus`) que mais se repete nas `FOCUS_GAMES` partidas do Rift
/// mais novas com uma que dá para conferir pelos fatos (`checkable`; empate, a mais recente), na
/// mesma rota se houver alguma, senão em qualquer rota. Um foco de CS, dano ou visão contra o elo não
/// vira a regra: o "cumpriu?" nunca apareceria para ela. Pegar a mais repetida, e não a da última
/// partida, segura a regra por algumas partidas (o coach dá uma regra para 3 a 5): com a da última,
/// ela trocava quase toda partida nas 40 do usuário (2026-12-10).
/// Partidas com foco olhadas para a regra ativa sem hábito (`active_rule`).
const FOCUS_GAMES: usize = 5;

pub(crate) fn active_rule(before: &[Line], lane: Option<usize>) -> Option<&'static str> {
    let (_, chosen) = chosen(before, lane);
    let recent = &chosen[..chosen.len().min(HABIT_GAMES)];
    if recent.len() >= MIN_GAMES
        && let Some(h) = review::habits(recent.iter().copied()).first()
    {
        return Some(h.id);
    }
    let wanted = lane.and_then(|i| LANES.get(i)).copied();
    let focus = |same: bool| {
        before
            .iter()
            .filter(|l| counts(l) && (!same || Some(l.lane.as_str()) == wanted))
            .filter_map(|l| review::rule_id(facts_of(l)?.focus.as_deref()?))
            .filter(|r| checkable(r))
            .take(FOCUS_GAMES)
            .enumerate()
            .fold(
                Vec::<(&'static str, usize, usize)>::new(),
                |mut acc, (i, r)| {
                    match acc.iter_mut().find(|(x, _, _)| *x == r) {
                        Some(e) => e.1 += 1,
                        None => acc.push((r, 1, i)),
                    }
                    acc
                },
            )
            .into_iter()
            .max_by_key(|(_, n, first)| (*n, std::cmp::Reverse(*first)))
            .map(|(r, _, _)| r)
    };
    focus(true).or_else(|| focus(false))
}

/// A regra `rule` foi cumprida na partida com os fatos `f` e na rota `lane`? Pelas mesmas funções e
/// cortes que disparam o ponto na análise: cumpriu = o ponto não disparou. `None` = não dá para
/// conferir pelos fatos.
/// - Mortes cedo, pego, ouro aos 15 e CS aos 10 (`review::HABIT_RULES`, os mesmos dos hábitos;
///   CS fora do suporte).
/// - Mortes em objetivo: nenhuma morte com monstro épico do inimigo logo depois (`DeathFact::lost`).
/// - Detectoras: comprou pelo menos uma (fora do suporte). Sem a do oponente nos fatos, conta só a sua.
/// - Causas de morte (`DeathTag`): nenhuma morte com a causa, nos fatos que têm as causas
///   (`FACTS_V`).
/// - As métricas contra a referência do elo ou o oponente (CS, dano, mortes, participação, visão),
///   a morte que mais custou, a vantagem jogada fora e a queda do farm dependem do que os fatos não
///   guardam: `None`.
pub(crate) fn kept(rule: &str, f: &Facts, lane: Option<usize>) -> Option<bool> {
    if let Some((_, fired)) = HABIT_RULES.iter().find(|(id, _)| *id == rule) {
        return fired(lane, f).map(|x| !x);
    }
    let deaths = f.deaths_log.as_deref();
    if let Some(tag) = DeathTag::ALL.into_iter().find(|t| t.id() == rule) {
        let tagged = deaths.filter(|_| f.v >= FACTS_V)?;
        return Some(!tagged.iter().any(|d| d.tags.contains(&tag)));
    }
    match rule {
        "objectiveDeaths" => deaths.map(|d| !d.iter().any(|x| x.lost.is_some())),
        "controlWards" => (lane != Some(SUPPORT)).then_some(f.control_wards > 0),
        _ => None,
    }
}

/// Dá para conferir a regra pelos fatos (`kept` não devolve sempre `None`): as dos hábitos, as
/// causas de morte, as mortes em objetivo e as detectoras.
pub(crate) fn checkable(rule: &str) -> bool {
    HABIT_RULES.iter().any(|(id, _)| *id == rule)
        || DeathTag::ALL.iter().any(|t| t.id() == rule)
        || matches!(rule, "objectiveDeaths" | "controlWards")
}

/// A partida conta para a regra: do Rift, sem refeita, com os fatos.
fn with_facts(l: &Line) -> Option<&Facts> {
    facts_of(l).filter(|_| counts(l))
}

/// Das partidas a partir de `from` (ela inclusive, para as mais velhas), as seguidas com os fatos em
/// que `rule` era a ativa (até `RULE_GAMES`): em quantas dava para conferir e em quantas foi cumprida.
fn record(lines: &[Line], from: usize, rule: &str) -> (usize, usize) {
    let (mut seen, mut games, mut kept_n) = (0, 0, 0);
    for j in from..lines.len() {
        let Some(f) = with_facts(&lines[j]) else {
            continue;
        };
        let lane = lane_of(&lines[j]);
        if active_rule(&lines[j + 1..], lane) != Some(rule) {
            break;
        }
        seen += 1;
        if let Some(k) = kept(rule, f, lane) {
            games += 1;
            kept_n += usize::from(k);
        }
        if seen == RULE_GAMES {
            break;
        }
    }
    (games, kept_n)
}

/// A regra da partida `id` (`Review::rule`): a ativa antes dela, se foi cumprida e o histórico da
/// regra até ela. `None` sem a partida, sem os fatos, sem regra ativa ou com uma regra que os fatos
/// não conferem.
pub(crate) fn game_rule(lines: &[Line], id: i64) -> Option<RuleCheck> {
    let i = lines.iter().position(|l| l.id == id)?;
    let f = with_facts(&lines[i])?;
    let lane = lane_of(&lines[i]);
    let rule = active_rule(&lines[i + 1..], lane)?;
    let kept = kept(rule, f, lane)?;
    let (games, kept_games) = record(lines, i, rule);
    Some(RuleCheck {
        rule,
        kept,
        games,
        kept_games,
    })
}

/// Refaz `Facts::rule`/`rule_kept` de todas as partidas do Rift com os fatos (`lines` da mais nova
/// para a mais velha). A regra de uma partida depende das mais velhas (hábitos e foco), então tudo é
/// refeito sempre que os fatos de alguma mudam (`Account::merge`, `set_game_focus`): a ordem em que o
/// `fill` relê as partidas não importa. `true` = algo mudou.
pub(crate) fn settle(lines: &mut [Line]) -> bool {
    let found: Vec<Option<(Option<String>, Option<bool>)>> = (0..lines.len())
        .map(|i| {
            let f = with_facts(&lines[i])?;
            let lane = lane_of(&lines[i]);
            let rule = active_rule(&lines[i + 1..], lane);
            Some((
                rule.map(str::to_string),
                rule.and_then(|r| kept(r, f, lane)),
            ))
        })
        .collect();
    let mut changed = false;
    for (l, v) in lines.iter_mut().zip(found) {
        let (Some((rule, kept)), Some(f)) = (v, l.detail.as_mut().and_then(|d| d.facts.as_mut()))
        else {
            continue;
        };
        if f.rule != rule || f.rule_kept != kept {
            (f.rule, f.rule_kept) = (rule, kept);
            changed = true;
        }
    }
    changed
}

/// A causa mais comum nas mortes das partidas com as causas (`FACTS_V`): pelo menos `TAG_MIN` e
/// `TAG_PCT`% dessas mortes; empate, a ordem de `DeathTag`.
fn tag(recent: &[&Line]) -> Option<PlanShare<DeathTag>> {
    let deaths: Vec<&DeathFact> = recent
        .iter()
        .filter(|l| {
            l.detail
                .as_ref()
                .and_then(|d| d.facts.as_ref())
                .is_some_and(|f| f.v >= FACTS_V)
        })
        .filter_map(|l| deaths_of(l))
        .flatten()
        .collect();
    let mut best: Option<(DeathTag, usize)> = None;
    for k in DeathTag::ALL {
        let n = deaths.iter().filter(|d| d.tags.contains(&k)).count();
        if best.is_none_or(|(_, b)| n > b) {
            best = Some((k, n));
        }
    }
    let (key, n) = best?;
    (n >= TAG_MIN && share(n, deaths.len(), TAG_PCT)).then_some(PlanShare {
        key,
        n,
        total: deaths.len(),
    })
}

/// O tipo de morte evitável mais comum, contado entre as evitáveis (`total` = elas).
fn cause(deaths: &[&DeathFact]) -> Option<PlanShare<DeathKind>> {
    let avoidable: Vec<&DeathFact> = deaths
        .iter()
        .copied()
        .filter(|d| AVOIDABLE.contains(&d.kind))
        .collect();
    most(&AVOIDABLE, &avoidable, |d| d.kind, CAUSE_MIN, CAUSE_PCT)
}

/// Os hábitos de agora (do mais frequente para o menos) e depois os corrigidos: hábito nas 20
/// anteriores que não é mais, desde que a regra valha em `MIN_GAMES` partidas de agora (sem isso não
/// se sabe se corrigiu).
fn habits(recent: &[&Line], before: &[&Line]) -> Vec<PlanHabit> {
    let now = review::habits(recent.iter().copied());
    let tally = review::tally(recent.iter().copied());
    let fixed = review::habits(before.iter().copied())
        .into_iter()
        .filter(|h| !now.iter().any(|n| n.id == h.id))
        .filter_map(|h| tally.iter().find(|t| t.id == h.id && t.total >= MIN_GAMES))
        .map(|t| (t, true));
    now.iter()
        .map(|h| (h, false))
        .chain(fixed)
        .map(|(h, fixed): (&Habit, bool)| PlanHabit {
            id: h.id,
            games: h.games,
            total: h.total,
            fixed,
        })
        .collect()
}

/// A janela de `RISK_SPAN` s (passo de `RISK_STEP`) com mais mortes antes dos 15 min; empate, a
/// mais cedo.
fn risk_window(deaths: &[&DeathFact]) -> Option<RiskWindow> {
    let early: Vec<i64> = deaths.iter().map(|d| d.t).filter(|t| *t < EARLY).collect();
    if early.len() < RISK_MIN_EARLY {
        return None;
    }
    let mut best: Option<(i64, usize)> = None;
    for from in (0..=EARLY - RISK_SPAN).step_by(RISK_STEP as usize) {
        let n = early
            .iter()
            .filter(|t| (from..from + RISK_SPAN).contains(*t))
            .count();
        if best.is_none_or(|(_, b)| n > b) {
            best = Some((from, n));
        }
    }
    let (from, n) = best?;
    (n >= RISK_MIN && share(n, early.len(), RISK_PCT)).then_some(RiskWindow {
        from,
        to: from + RISK_SPAN,
        deaths: n,
        early: early.len(),
    })
}

/// Entre `keys` (na ordem de desempate), a mais comum nas mortes; só com `min` e `pct`% de todas.
fn most<K: Copy + PartialEq>(
    keys: &[K],
    deaths: &[&DeathFact],
    key: impl Fn(&DeathFact) -> K,
    min: usize,
    pct: usize,
) -> Option<PlanShare<K>> {
    let mut best: Option<(K, usize)> = None;
    for &k in keys {
        let n = deaths.iter().filter(|d| key(d) == k).count();
        if best.is_none_or(|(_, b)| n > b) {
            best = Some((k, n));
        }
    }
    let (k, n) = best?;
    (n >= min && share(n, deaths.len(), pct)).then_some(PlanShare {
        key: k,
        n,
        total: deaths.len(),
    })
}

/// Você com `champion` na rota `lane` (`None` = qualquer) em todas as partidas guardadas do Rift
/// (com as mortes ou não). `None` sem campeão ou sem partidas.
fn champion_record(lines: &[Line], lane: Option<&str>, champion: i64) -> Option<ChampionRecord> {
    if champion <= 0 {
        return None;
    }
    let games: Vec<&Line> = lines
        .iter()
        .filter(|l| counts(l) && l.champion == champion)
        .filter(|l| lane.is_none_or(|name| l.lane == name))
        .collect();
    (!games.is_empty()).then(|| ChampionRecord {
        id: champion,
        games: games.len(),
        wins: games.iter().filter(|l| l.win).count(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::Detail;
    use crate::progress::Facts;

    const JUNGLE: usize = 1;

    fn death(t: i64, zone: Zone, kind: DeathKind) -> DeathFact {
        DeathFact {
            t,
            x: 7000,
            y: 7000,
            zone,
            kind,
            allies: 0,
            lost: None,
            tags: vec![],
        }
    }

    /// Uma partida com as causas (`FACTS_V`): uma morte por item de `tags`.
    fn tagged(id: i64, tags: &[&[DeathTag]]) -> Line {
        let log = tags
            .iter()
            .map(|t| DeathFact {
                tags: t.to_vec(),
                ..death(1500, Zone::River, DeathKind::Solo)
            })
            .collect();
        let mut l = game(id, "jungle", log);
        l.detail.as_mut().unwrap().facts.as_mut().unwrap().v = FACTS_V;
        l
    }

    #[test]
    fn most_common_cause_only_from_games_with_the_causes() {
        use DeathTag::{Greedy, Overextended, Revenge};
        // 5 partidas, 10 mortes com as causas: 3 gananciosas (uma também longe demais) e 2 vinganças.
        let mut lines = vec![
            tagged(1, &[&[Greedy], &[Revenge]]),
            tagged(2, &[&[Greedy, Overextended], &[]]),
            tagged(3, &[&[Greedy], &[Revenge]]),
            tagged(4, &[&[], &[]]),
            tagged(5, &[&[], &[]]),
        ];
        let p = plan(&lines, Some(JUNGLE), 0);
        assert_eq!(
            p.tag,
            Some(PlanShare {
                key: Greedy,
                n: 3,
                total: 10
            })
        );
        // Partidas de antes das causas (versão 0) não entram nem no total: com mais 10 mortes delas
        // o resultado é o mesmo.
        lines.push(calm(6, "jungle"));
        let mut old = tagged(7, &[&[Revenge][..]; 9]);
        old.detail.as_mut().unwrap().facts.as_mut().unwrap().v = 0;
        lines.push(old);
        assert_eq!(plan(&lines, Some(JUNGLE), 0).tag, p.tag);
        // Empate: a ordem de `DeathTag` (a vingança vem antes da ganância).
        let tie = vec![
            tagged(1, &[&[Greedy], &[Revenge]]),
            tagged(2, &[&[Greedy], &[Revenge]]),
            tagged(3, &[&[Greedy], &[Revenge]]),
            tagged(4, &[&[]]),
            tagged(5, &[&[]]),
        ];
        assert_eq!(plan(&tie, Some(JUNGLE), 0).tag.unwrap().key, Revenge);
        // Menos de 3, ou menos de 25% das mortes: nada.
        let two = vec![
            tagged(1, &[&[Greedy]]),
            tagged(2, &[&[Greedy]]),
            tagged(3, &[&[]]),
            tagged(4, &[&[]]),
            tagged(5, &[&[]]),
        ];
        assert_eq!(plan(&two, Some(JUNGLE), 0).tag, None);
        let spread = vec![
            tagged(1, &[&[Greedy], &[], &[], &[]]),
            tagged(2, &[&[Greedy], &[], &[], &[]]),
            tagged(3, &[&[Greedy], &[], &[], &[]]),
            tagged(4, &[&[], &[], &[]]),
            tagged(5, &[&[]]),
        ];
        assert_eq!(plan(&spread, Some(JUNGLE), 0).tag, None);
    }

    /// Uma partida do Rift na rota `lane`, com as mortes `log` (números inventados).
    fn game(id: i64, lane: &str, log: Vec<DeathFact>) -> Line {
        let early = log.iter().filter(|d| d.t < EARLY).count() as i64;
        Line {
            id,
            created: 1_000_000 - id,
            map: RIFT_MAP,
            lane: lane.into(),
            champion: 64,
            win: id % 2 == 0,
            deaths: log.len() as i64,
            detail: Some(Detail {
                facts: Some(Facts {
                    deaths: log.len() as i64,
                    deaths15: early,
                    gold_diff15: Some(0.0),
                    cs_diff10: Some(0.0),
                    deaths_log: Some(log),
                    ..Default::default()
                }),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    fn calm(id: i64, lane: &str) -> Line {
        game(
            id,
            lane,
            vec![death(1500, Zone::River, DeathKind::Teamfight)],
        )
    }

    #[test]
    fn few_games_give_only_the_counts() {
        let lines: Vec<Line> = (1..=4).map(|i| calm(i, "jungle")).collect();
        let p = plan(&lines, Some(JUNGLE), 64);
        assert_eq!((p.lane, p.games, p.deaths), (None, 4, 4));
        assert!(p.habits.is_empty() && p.risk_window.is_none());
        assert!(p.hotspot.is_none() && p.cause.is_none());
        // O campeão vem de todas as partidas, mesmo com poucas.
        assert_eq!(
            p.champion,
            Some(ChampionRecord {
                id: 64,
                games: 4,
                wins: 2
            })
        );
        assert_eq!(plan(&[], None, 64), HistoryPlan::default());
    }

    #[test]
    fn only_rift_games_with_deaths_count() {
        let mut lines: Vec<Line> = (1..=5).map(|i| calm(i, "top")).collect();
        // Refeita, ARAM e fatos de antes das mortes ficam de fora.
        lines.push(Line {
            remake: true,
            ..calm(6, "top")
        });
        lines.push(Line {
            map: 12,
            ..calm(7, "top")
        });
        let mut old = calm(8, "top");
        old.detail
            .as_mut()
            .unwrap()
            .facts
            .as_mut()
            .unwrap()
            .deaths_log = None;
        lines.push(old);
        let p = plan(&lines, Some(0), 0);
        assert_eq!((p.lane, p.games), (Some("top"), 5));
        assert!(p.champion.is_none(), "sem campeão");
    }

    #[test]
    fn the_lane_only_with_enough_games_there() {
        let mut lines: Vec<Line> = (1..=4).map(|i| calm(i, "jungle")).collect();
        lines.extend((5..=10).map(|i| calm(i, "middle")));
        // 4 na selva: usa todas.
        let p = plan(&lines, Some(JUNGLE), 64);
        assert_eq!((p.lane, p.games), (None, 10));
        assert_eq!(p.champion.as_ref().map(|c| c.games), Some(10));
        // 6 no meio: só o meio, e o campeão só no meio.
        let p = plan(&lines, Some(2), 64);
        assert_eq!((p.lane, p.games), (Some("middle"), 6));
        assert_eq!(p.champion.as_ref().map(|c| c.games), Some(6));
        // Sem rota: todas.
        assert_eq!(plan(&lines, None, 0).lane, None);
    }

    #[test]
    fn only_the_newest_twenty() {
        let lines: Vec<Line> = (1..=30).map(|i| calm(i, "top")).collect();
        let p = plan(&lines, Some(0), 64);
        assert_eq!((p.games, p.deaths), (HABIT_GAMES, HABIT_GAMES));
        // O V–D do campeão é de todas.
        assert_eq!(p.champion.as_ref().map(|c| c.games), Some(30));
    }

    #[test]
    fn current_habits_first_then_the_fixed_ones() {
        let early = |n: usize| -> Vec<DeathFact> {
            (0..n)
                .map(|i| death(200 + i as i64 * 60, Zone::Top, DeathKind::Skirmish))
                .collect()
        };
        let gank = || {
            vec![
                death(1000, Zone::River, DeathKind::Caught),
                death(1300, Zone::River, DeathKind::Caught),
            ]
        };
        let mut lines = Vec::new();
        // Agora (as 20 mais novas): pego em 10, morre cedo em 7, sem nada nas outras.
        for i in 1..=20 {
            let mut g = calm(i, "top");
            let f = g.detail.as_mut().unwrap().facts.as_mut().unwrap();
            if i <= 10 {
                f.caught = 2;
                f.deaths_log = Some(gank());
            }
            if i > 13 {
                f.deaths15 = 4;
                f.deaths_log = Some(early(4));
            }
            lines.push(g);
        }
        // Antes (21ª–40ª): ouro aos 15 atrás em 12; pego em 8.
        for i in 21..=40 {
            let mut g = calm(i, "top");
            let f = g.detail.as_mut().unwrap().facts.as_mut().unwrap();
            if i <= 32 {
                f.gold_diff15 = Some(-2500.0);
            }
            if i > 32 {
                f.caught = 2;
            }
            lines.push(g);
        }
        let p = plan(&lines, Some(0), 0);
        let got: Vec<_> = p
            .habits
            .iter()
            .map(|h| (h.id, h.games, h.total, h.fixed))
            .collect();
        assert_eq!(
            got,
            [
                ("caught", 10, 20, false),
                ("earlyDeaths", 7, 20, false),
                // Corrigido: era hábito antes e agora não aparece.
                ("laneGold", 0, 20, true),
            ]
        );
    }

    #[test]
    fn risk_window_needs_a_real_cluster() {
        // 6 mortes cedo: 4 entre 4:00 e 6:00, as outras espalhadas.
        let log = [
            death(250, Zone::Top, DeathKind::Solo),
            death(260, Zone::Top, DeathKind::Solo),
            death(300, Zone::Top, DeathKind::Solo),
            death(355, Zone::Top, DeathKind::Solo),
            death(700, Zone::River, DeathKind::Skirmish),
            death(860, Zone::River, DeathKind::Skirmish),
            death(1500, Zone::River, DeathKind::Teamfight),
        ];
        let deaths: Vec<&DeathFact> = log.iter().collect();
        // 3:30–5:30 tem 250, 260 e 300; 4:00–6:00, as 4 (a de 6:00 já fica de fora).
        assert_eq!(
            risk_window(&deaths),
            Some(RiskWindow {
                from: 240,
                to: 360,
                deaths: 4,
                early: 6
            })
        );
        // Empate: a mais cedo.
        let tie = [
            death(10, Zone::Top, DeathKind::Solo),
            death(20, Zone::Top, DeathKind::Solo),
            death(30, Zone::Top, DeathKind::Solo),
            death(600, Zone::Top, DeathKind::Solo),
            death(610, Zone::Top, DeathKind::Solo),
            death(620, Zone::Top, DeathKind::Solo),
        ];
        let w = risk_window(&tie.iter().collect::<Vec<_>>()).unwrap();
        assert_eq!((w.from, w.deaths), (0, 3));
        // Menos de 5 mortes cedo: nada.
        assert_eq!(risk_window(&deaths[..4]), None);
        // Espalhadas (menos de 25% numa janela): nada.
        let spread: Vec<DeathFact> = (0..10)
            .map(|i| death(i * 90, Zone::Top, DeathKind::Solo))
            .collect();
        assert_eq!(risk_window(&spread.iter().collect::<Vec<_>>()), None);
    }

    #[test]
    fn hotspot_and_cause_need_a_share_of_all_deaths() {
        let mut lines: Vec<Line> = (1..=5).map(|i| calm(i, "top")).collect();
        // 4 mortes no rio (as das partidas calmas) e 4 emboscadas na selva aliada.
        let ganks: Vec<DeathFact> = (0..4)
            .map(|i| death(300 + i * 200, Zone::AllyJungle, DeathKind::Ganked))
            .collect();
        lines[0] = game(1, "top", ganks);
        let p = plan(&lines, Some(0), 0);
        assert_eq!(p.deaths, 8);
        // Rio e selva aliada empatam com 4 de 8 (50% ≥ 25%): vence a ordem de `Zone`, o rio.
        // Emboscada: 4 das 4 evitáveis; luta de time não entra.
        assert_eq!(
            p.hotspot,
            Some(PlanShare {
                key: Zone::River,
                n: 4,
                total: 8
            })
        );
        assert_eq!(
            p.cause,
            Some(PlanShare {
                key: DeathKind::Ganked,
                n: 4,
                total: 4
            })
        );
        // Menos de 3 do mesmo tipo: nada.
        let few: Vec<DeathFact> = (0..2)
            .map(|i| death(300 + i * 200, Zone::Top, DeathKind::Solo))
            .collect();
        let deaths: Vec<&DeathFact> = few.iter().collect();
        assert!(cause(&deaths).is_none());
        assert!(most(&ZONES, &deaths, |d| d.zone, HOTSPOT_MIN, HOTSPOT_PCT).is_none());
        // Entre as evitáveis: 4 pegos de 10 evitáveis = 40% (vale), mesmo com 30 lutas de time.
        let mut list: Vec<DeathFact> = (0..4)
            .map(|i| death(i, Zone::River, DeathKind::Caught))
            .collect();
        list.extend((0..3).map(|i| death(i, Zone::Top, DeathKind::Solo)));
        list.extend((0..3).map(|i| death(i, Zone::Top, DeathKind::Ganked)));
        list.extend((0..30).map(|i| death(i, Zone::River, DeathKind::Teamfight)));
        let deaths: Vec<&DeathFact> = list.iter().collect();
        assert_eq!(
            cause(&deaths),
            Some(PlanShare {
                key: DeathKind::Caught,
                n: 4,
                total: 10
            })
        );
        // Mais uma solo: 4 de 11 (36%), nada.
        list.push(death(1, Zone::Top, DeathKind::Solo));
        let deaths: Vec<&DeathFact> = list.iter().collect();
        assert!(cause(&deaths).is_none());
    }

    #[test]
    fn serializes_with_the_window_names() {
        let lines: Vec<Line> = (1..=5).map(|i| calm(i, "jungle")).collect();
        let v = serde_json::to_value(plan(&lines, Some(JUNGLE), 64)).unwrap();
        for k in [
            "lane",
            "games",
            "deaths",
            "habits",
            "riskWindow",
            "hotspot",
            "cause",
            "tag",
            "rule",
            "lostPhase",
            "champion",
        ] {
            assert!(v.get(k).is_some(), "{k}");
        }
        assert_eq!(v["lane"], "jungle");
        assert_eq!(v["hotspot"]["key"], "river");
        let z = serde_json::to_value(Zone::AllyJungle).unwrap();
        assert_eq!(z, "allyJungle");
    }

    // ----- Fase da derrota, regra ativa e "cumpriu a regra?" -----

    const MIDDLE: usize = 2;

    /// Partida calma (sem hábito) com as causas (`FACTS_V`) e a regra do foco `focus`; `tags`: as
    /// causas de cada morte.
    fn with_focus(id: i64, lane: &str, focus: Option<&str>, tags: &[&[DeathTag]]) -> Line {
        let mut l = tagged(id, tags);
        l.lane = lane.into();
        let f = l.detail.as_mut().unwrap().facts.as_mut().unwrap();
        f.focus = focus.map(str::to_string);
        l
    }

    fn facts(l: &Line) -> &Facts {
        facts_of(l).unwrap()
    }

    #[test]
    fn next_rule_is_the_plan_rule_in_the_lane_or_the_main_one() {
        // Duas na selva com "pego" e uma no meio com "vingança" (a mais nova): a mais jogada é a selva.
        let lines = vec![
            with_focus(1, "middle", Some("revenge"), &[]),
            with_focus(2, "jungle", Some("caught"), &[]),
            with_focus(3, "jungle", Some("caught"), &[]),
        ];
        assert_eq!(rule_lane(None, &lines), Some(JUNGLE));
        assert_eq!(rule_lane(Some("middle"), &lines), Some(MIDDLE));
        assert_eq!(rule_lane(Some("nenhuma"), &lines), None);
        assert_eq!(rule_lane(None, &[]), None);
        // A inicial (rota mais jogada) e o "Seu plano" na mesma rota dão a mesma regra e o mesmo
        // histórico; a partida no meio usa a regra do meio.
        let home = next_rule(&lines, rule_lane(None, &lines)).unwrap();
        assert_eq!(home.rule, "caught");
        assert_eq!(plan(&lines, Some(JUNGLE), 0).rule, Some(home.clone()));
        assert_eq!(
            next_rule(&lines, rule_lane(Some("middle"), &lines)).map(|r| r.rule),
            Some("revenge")
        );
        assert_eq!(next_rule(&[], None), None);
        let json = serde_json::to_value(&home).unwrap();
        assert_eq!(json["rule"], "caught");
        assert!(json["games"].is_u64() && json["kept"].is_u64());
    }

    #[test]
    fn active_rule_is_the_top_habit_then_the_last_focus() {
        // 5 partidas na selva com 3 mortes cedo (o corte do caçador) e um foco: o hábito vence.
        let mut lines: Vec<Line> = (1..=5)
            .map(|i| {
                let mut l = with_focus(i, "jungle", Some("greedy"), &[]);
                l.detail.as_mut().unwrap().facts.as_mut().unwrap().deaths15 = 3;
                l
            })
            .collect();
        assert_eq!(active_rule(&lines, Some(JUNGLE)), Some("earlyDeaths"));
        // Com 4 partidas não há hábito: vale o foco da mais nova.
        assert_eq!(active_rule(&lines[1..], Some(JUNGLE)), Some("greedy"));
        // Sem hábito: o foco da partida mais nova da mesma rota que tem um...
        lines = vec![
            with_focus(1, "middle", Some("revenge"), &[]),
            with_focus(2, "jungle", None, &[]),
            with_focus(3, "jungle", Some("caught"), &[]),
            with_focus(4, "middle", Some("laneCs"), &[]),
        ];
        assert_eq!(active_rule(&lines, Some(JUNGLE)), Some("caught"));
        assert_eq!(active_rule(&lines, Some(MIDDLE)), Some("revenge"));
        // ... e, sem nenhuma na rota (ou sem rota), a mais nova de qualquer uma.
        assert_eq!(active_rule(&lines, Some(0)), Some("revenge"));
        assert_eq!(active_rule(&lines, None), Some("revenge"));
        // Regra que a janela não conhece, refeita e ARAM não valem.
        lines[0]
            .detail
            .as_mut()
            .unwrap()
            .facts
            .as_mut()
            .unwrap()
            .focus = Some("nova".into());
        lines[3].remake = true;
        lines.push(Line {
            map: 12,
            ..with_focus(5, "middle", Some("deaths"), &[])
        });
        assert_eq!(active_rule(&lines, Some(MIDDLE)), Some("caught"));
        assert_eq!(active_rule(&[], Some(MIDDLE)), None);
        // Foco que os fatos não conferem (CS contra o elo) é pulado: vale o mais novo que confere.
        let lines = vec![
            with_focus(1, "jungle", Some("cs"), &[]),
            with_focus(2, "jungle", Some("vision"), &[]),
            with_focus(3, "jungle", Some("greedy"), &[]),
        ];
        assert_eq!(active_rule(&lines, Some(JUNGLE)), Some("greedy"));
        assert!(checkable("objectiveDeaths") && checkable("laneCs") && checkable("revenge"));
        assert!(!checkable("cs") && !checkable("costlyDeath") && !checkable("thrown"));
        // `kept` e `checkable` concordam em todas as regras da análise.
        let f = Facts {
            deaths_log: Some(vec![]),
            v: FACTS_V,
            gold_diff15: Some(0.0),
            cs_diff10: Some(0.0),
            ..Default::default()
        };
        for r in review::RULES {
            assert_eq!(kept(r, &f, Some(MIDDLE)).is_some(), checkable(r), "{r}");
        }
    }

    #[test]
    fn kept_uses_the_same_rules_as_the_review() {
        use DeathTag::*;
        let base = Facts {
            deaths_log: Some(vec![]),
            v: FACTS_V,
            ..Default::default()
        };
        let with = |f: &dyn Fn(&mut Facts)| {
            let mut x = base.clone();
            f(&mut x);
            x
        };
        let k = |rule: &str, f: &Facts, lane: usize| kept(rule, f, Some(lane));
        // Mortes cedo: 4 no meio já disparam; 3 só no caçador.
        assert_eq!(
            k("earlyDeaths", &with(&|f| f.deaths15 = 4), MIDDLE),
            Some(false)
        );
        assert_eq!(
            k("earlyDeaths", &with(&|f| f.deaths15 = 3), MIDDLE),
            Some(true)
        );
        assert_eq!(
            k("earlyDeaths", &with(&|f| f.deaths15 = 3), JUNGLE),
            Some(false)
        );
        // Pego: 2 já é o ponto.
        assert_eq!(k("caught", &with(&|f| f.caught = 2), MIDDLE), Some(false));
        assert_eq!(k("caught", &with(&|f| f.caught = 1), MIDDLE), Some(true));
        // Ouro aos 15: atrás pelo corte da rota (atirador 1.700); na frente cumpre; sem o dado, nada.
        assert_eq!(
            k("laneGold", &with(&|f| f.gold_diff15 = Some(-1700.0)), 3),
            Some(false)
        );
        assert_eq!(
            k("laneGold", &with(&|f| f.gold_diff15 = Some(-1600.0)), 3),
            Some(true)
        );
        assert_eq!(
            k("laneGold", &with(&|f| f.gold_diff15 = Some(3000.0)), 3),
            Some(true)
        );
        assert_eq!(k("laneGold", &base, 3), None);
        // CS aos 10: o suporte não tem a regra.
        assert_eq!(
            k("laneCs", &with(&|f| f.cs_diff10 = Some(-17.0)), MIDDLE),
            Some(false)
        );
        assert_eq!(
            k("laneCs", &with(&|f| f.cs_diff10 = Some(-16.0)), MIDDLE),
            Some(true)
        );
        assert_eq!(
            k("laneCs", &with(&|f| f.cs_diff10 = Some(-40.0)), SUPPORT),
            None
        );
        // Morte com objetivo do inimigo logo depois; sem a lista das mortes, nada.
        let lost = DeathFact {
            lost: Some(crate::game::Objective::Dragon),
            ..death(600, Zone::River, DeathKind::Skirmish)
        };
        let died = |d: DeathFact| with(&move |f: &mut Facts| f.deaths_log = Some(vec![d.clone()]));
        assert_eq!(k("objectiveDeaths", &died(lost), MIDDLE), Some(false));
        let plain = death(600, Zone::River, DeathKind::Skirmish);
        assert_eq!(
            k("objectiveDeaths", &died(plain.clone()), MIDDLE),
            Some(true)
        );
        assert_eq!(k("objectiveDeaths", &Facts::default(), MIDDLE), None);
        // Detectoras: comprou uma; o suporte não tem a regra.
        assert_eq!(k("controlWards", &base, MIDDLE), Some(false));
        assert_eq!(
            k("controlWards", &with(&|f| f.control_wards = 1), MIDDLE),
            Some(true)
        );
        assert_eq!(k("controlWards", &base, SUPPORT), None);
        // Cada causa: nenhuma morte com ela. Fatos de antes das causas, ou sem as mortes: nada.
        for tag in DeathTag::ALL {
            let marked = DeathFact {
                tags: vec![tag],
                ..plain.clone()
            };
            assert_eq!(
                k(tag.id(), &died(marked.clone()), MIDDLE),
                Some(false),
                "{tag:?}"
            );
            assert_eq!(
                k(tag.id(), &died(plain.clone()), MIDDLE),
                Some(true),
                "{tag:?}"
            );
            let old = Facts {
                v: FACTS_V - 1,
                ..died(marked)
            };
            assert_eq!(k(tag.id(), &old, MIDDLE), None, "{tag:?}");
            assert_eq!(k(tag.id(), &Facts::default(), MIDDLE), None, "{tag:?}");
        }
        assert_eq!(k(Greedy.id(), &base, MIDDLE), Some(true));
        // O que os fatos não guardam: nada, em qualquer partida.
        let unchecked = [
            "cs",
            "damage",
            "deaths",
            "kp",
            "vision",
            "costlyDeath",
            "thrown",
            "farmDrop",
        ];
        let full = with(&|f| {
            f.gold_diff15 = Some(0.0);
            f.cs_diff10 = Some(0.0);
        });
        for rule in review::RULES {
            let got = k(rule, &full, MIDDLE);
            assert_eq!(got.is_none(), unchecked.contains(&rule), "{rule}: {got:?}");
        }
        assert_eq!(k("nada", &full, MIDDLE), None);
    }

    /// Partidas no meio, sem hábito, da mais nova para a mais velha: o foco de cada uma é a regra da
    /// seguinte; `greedy` diz se ela teve uma morte gananciosa.
    fn chain(focus: &[(Option<&str>, bool)]) -> Vec<Line> {
        focus
            .iter()
            .zip(1..)
            .map(|((rule, greedy), id)| {
                let tags: &[&[DeathTag]] = if *greedy {
                    &[&[DeathTag::Greedy]]
                } else {
                    &[&[]]
                };
                with_focus(id, "middle", *rule, tags)
            })
            .collect()
    }

    #[test]
    fn game_rule_counts_since_it_became_active() {
        // Regras ativas (a do foco da seguinte): 1, 2 e 3 com a ganância; 4 com a vingança.
        let lines = chain(&[
            (None, true),
            (Some("greedy"), false),
            (Some("greedy"), false),
            (Some("greedy"), true),
            (Some("revenge"), false),
        ]);
        let r = game_rule(&lines, 1).unwrap();
        assert_eq!(
            r,
            RuleCheck {
                rule: "greedy",
                kept: false,
                games: 3,
                kept_games: 2
            }
        );
        // Na 3, a regra era a mesma desde ela: 1 de 1.
        let r = game_rule(&lines, 3).unwrap();
        assert_eq!((r.kept, r.games, r.kept_games), (true, 1, 1));
        assert_eq!(game_rule(&lines, 4).unwrap().rule, "revenge");
        // A mais velha não tinha regra; partida que não está aqui, nada.
        assert_eq!(game_rule(&lines, 5), None);
        assert_eq!(game_rule(&lines, 99), None);
        // No máximo as 10 mais novas com a regra.
        let long = chain(&[(Some("greedy"), false); 15]);
        let r = game_rule(&long, 1).unwrap();
        assert_eq!((r.games, r.kept_games), (10, 10));
        // Regra que os fatos não conferem: nada a mostrar.
        let unchecked = chain(&[(None, false), (Some("cs"), false)]);
        assert_eq!(game_rule(&unchecked, 1), None);
        // ... e ela não entra no "cumprida em": vale, mas não se confere.
        let mixed = chain(&[(None, false), (Some("cs"), false), (Some("cs"), false)]);
        assert_eq!(record(&mixed, 0, "cs"), (0, 0));
    }

    #[test]
    fn plan_shows_the_rule_for_the_next_game() {
        let mut lines = chain(&[
            (None, true),
            (Some("greedy"), false),
            (Some("greedy"), false),
            (Some("greedy"), true),
            (Some("revenge"), false),
        ]);
        // A próxima herda o foco mais novo (a 1 não tem: o da 2); nas 3 mais novas ela já valia.
        let p = plan(&lines, Some(MIDDLE), 0);
        assert_eq!(
            p.rule,
            Some(PlanRule {
                rule: "greedy",
                games: 3,
                kept: 2
            })
        );
        // Um foco diferente na última partida não troca a regra: vale a que mais se repete.
        let set = |lines: &mut Vec<Line>, i: usize, r: &str| {
            lines[i]
                .detail
                .as_mut()
                .unwrap()
                .facts
                .as_mut()
                .unwrap()
                .focus = Some(r.into());
        };
        set(&mut lines, 0, "caught");
        assert_eq!(
            plan(&lines, Some(MIDDLE), 0).rule.map(|r| r.rule),
            Some("greedy")
        );
        // Repetida tanto quanto a outra e mais recente, a regra nova entra, ainda sem partidas.
        set(&mut lines, 1, "caught");
        let p = plan(&lines, Some(MIDDLE), 0);
        assert_eq!(
            p.rule,
            Some(PlanRule {
                rule: "caught",
                games: 0,
                kept: 0
            })
        );
        let v = serde_json::to_value(&p).unwrap();
        assert_eq!(
            v["rule"],
            serde_json::json!({"rule": "caught", "games": 0, "kept": 0})
        );
    }

    #[test]
    fn settle_fills_the_rule_of_every_game_whatever_was_there() {
        let mut lines = chain(&[
            (None, true),
            (Some("greedy"), false),
            (Some("revenge"), false),
        ]);
        // Valores velhos (de antes de um `fill`) não importam: tudo é refeito.
        let f = lines[2].detail.as_mut().unwrap().facts.as_mut().unwrap();
        (f.rule, f.rule_kept) = (Some("caught".into()), Some(true));
        assert!(settle(&mut lines));
        let got: Vec<_> = lines
            .iter()
            .map(|l| (facts(l).rule.as_deref(), facts(l).rule_kept))
            .collect();
        assert_eq!(
            got,
            [
                (Some("greedy"), Some(false)),
                (Some("revenge"), Some(true)),
                (None, None)
            ]
        );
        assert!(!settle(&mut lines), "nada mudou");
    }

    #[test]
    fn account_keeps_the_rules_settled() {
        use crate::profile::Account;
        let lines = chain(&[
            (None, true),
            (Some("greedy"), false),
            (Some("revenge"), false),
        ]);
        let mut a = Account::default();
        // Da mais velha para a mais nova, ou ao contrário (o `fill`): o mesmo resultado.
        for l in lines.iter().rev() {
            assert!(a.merge(l.clone()));
        }
        let mut b = Account::default();
        for l in &lines {
            assert!(b.merge(l.clone()));
        }
        assert_eq!(a.games, b.games);
        let rule = |a: &Account, id| facts(a.line(id).unwrap()).rule.clone();
        assert_eq!(rule(&a, 1).as_deref(), Some("greedy"));
        // Lida de novo (os fatos refeitos vêm sem a regra): nada muda.
        assert!(!a.merge(lines[0].clone()));
        // A análise da 2 mostrou outra regra: ela vira a regra ativa da 1.
        assert!(a.set_game_focus(2, Some("caught")));
        assert_eq!(rule(&a, 1).as_deref(), Some("caught"));
        assert_eq!(facts(a.line(1).unwrap()).rule_kept, Some(true));
    }

    #[test]
    fn the_phase_you_lose_in_needs_three_losses_and_a_share() {
        let lost = |id: i64, win: bool, phase: Option<GamePhase>| {
            let mut l = calm(id, "top");
            l.win = win;
            l.detail
                .as_mut()
                .unwrap()
                .facts
                .as_mut()
                .unwrap()
                .lost_phase = phase;
            l
        };
        use GamePhase::*;
        // 4 derrotas com a fase: 3 no meio (75%). A vitória e a derrota sem o dado não contam.
        let lines = vec![
            lost(1, false, Some(Mid)),
            lost(2, false, Some(Early)),
            lost(3, false, Some(Mid)),
            lost(4, true, Some(Early)),
            lost(5, false, None),
            lost(6, false, Some(Mid)),
        ];
        assert_eq!(
            plan(&lines, Some(0), 0).lost_phase,
            Some(PlanShare {
                key: Mid,
                n: 3,
                total: 4
            })
        );
        // Duas só: nada.
        assert_eq!(plan(&lines[..5], Some(0), 0).lost_phase, None);
        // 3 de 8 (37%): nada.
        let mut spread = lines.clone();
        spread.extend((7..=8).map(|i| lost(i, false, Some(Late))));
        spread.extend((9..=10).map(|i| lost(i, false, Some(Early))));
        assert_eq!(plan(&spread, Some(0), 0).lost_phase, None);
    }
}
