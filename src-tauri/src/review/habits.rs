//! Os cortes da fase de rotas e das mortes e os hábitos: os pontos da partida que se repetem nas
//! suas últimas partidas (`recurring`), pelas mesmas regras de `moments`.

use super::*;

// ----- Cortes da fase de rotas e das mortes: valem na partida (`moments`) e nos hábitos -----
// (`recurring`), pelas funções abaixo, para os dois nunca contarem diferente. Um por rota, na ordem
// de `LANES` (topo, selva, meio, atirador, suporte): quarto de cima de cada rota em 173 ranqueadas
// (os 10 jogadores de cada uma), `lol calibrate lanes` do lol-review em 2026-12-10. Sem rota, o meio.

/// Mortes antes deste tempo (ms) são cedo.
pub(super) const EARLY: i64 = 15 * 60_000;
/// Mortes cedo que já são um ponto: o inteiro cujo "≥" fica mais perto do quarto de cima (≥ p75
/// marcaria uns 40%). O caçador, que roda o mapa, com uma a menos.
const EARLY_DEATHS: [usize; 5] = [4, 3, 4, 4, 4];
/// Emboscadas/pegas numa partida que já são um ponto.
const CAUGHT: usize = 2;
/// Diferença com o oponente de rota (p75 da diferença absoluta): ouro aos 15 e CS aos 10. O CS do
/// suporte não conta (a diferença é de poucas tropas e não diz nada da rota).
pub(super) const LANE_GOLD: [i64; 5] = [2000, 1300, 1600, 1700, 850];
pub(super) const LANE_CS: [Option<i64>; 5] = [Some(23), Some(21), Some(17), Some(17), None];
/// Hábitos: das últimas `HABIT_GAMES` partidas do Rift com os fatos, o ponto que aparece em pelo
/// menos `HABIT_MIN` delas e em um terço das que contam.
pub(crate) const HABIT_GAMES: usize = 20;
const HABIT_MIN: usize = 3;

/// O corte da rota numa tabela por `LANES`.
fn by_lane<T: Copy>(table: &[T; 5], lane: Option<usize>) -> T {
    table[lane.filter(|l| *l < table.len()).unwrap_or(MIDDLE)]
}

pub(super) fn early_deaths(n: usize, lane: Option<usize>) -> bool {
    n >= by_lane(&EARLY_DEATHS, lane)
}

pub(super) fn lane_gold(lane: Option<usize>) -> i64 {
    by_lane(&LANE_GOLD, lane)
}

/// O corte do CS aos 10 contra o oponente (`None` = não vale para a rota: o suporte).
pub(super) fn lane_cs(lane: Option<usize>) -> Option<i64> {
    by_lane(&LANE_CS, lane)
}

pub(super) fn caught_often(n: usize) -> bool {
    n >= CAUGHT
}

/// A diferença com o oponente já conta (para cima ou para baixo).
pub(super) fn lane_gap(diff: f64, cut: i64) -> bool {
    diff.abs() >= cut as f64
}

/// Um ponto da partida que se repete: em `games` das `total` partidas recentes em que a regra vale.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Habit {
    /// O id do ponto (`Tip::id`).
    pub id: &'static str,
    pub games: usize,
    pub total: usize,
}

/// Regra de um ponto sobre os fatos guardados (`None` = não vale para esta partida).
pub(crate) type HabitRule = fn(Option<usize>, &Facts) -> Option<bool>;

fn count(n: i64) -> usize {
    usize::try_from(n).unwrap_or(0)
}

/// Atrás do oponente: só o lado ruim da diferença é um ponto a melhorar.
fn lane_behind(d: f64, cut: i64) -> bool {
    d < 0.0 && lane_gap(d, cut)
}

fn early_deaths_fired(lane: Option<usize>, f: &Facts) -> Option<bool> {
    Some(early_deaths(count(f.deaths15), lane))
}

fn caught_fired(_: Option<usize>, f: &Facts) -> Option<bool> {
    Some(caught_often(count(f.caught)))
}

fn lane_gold_fired(lane: Option<usize>, f: &Facts) -> Option<bool> {
    f.gold_diff15.map(|d| lane_behind(d, lane_gold(lane)))
}

fn lane_cs_fired(lane: Option<usize>, f: &Facts) -> Option<bool> {
    let cut = lane_cs(lane)?;
    f.cs_diff10.map(|d| lane_behind(d, cut))
}

/// Os pontos que os fatos guardados conseguem refazer, pelas mesmas funções e cortes de `moments`:
/// os hábitos (`tally`) e o "cumpriu a regra?" (`history::kept`).
pub(crate) const HABIT_RULES: [(&str, HabitRule); 4] = [
    ("earlyDeaths", early_deaths_fired),
    ("caught", caught_fired),
    ("laneGold", lane_gold_fired),
    ("laneCs", lane_cs_fired),
];

/// Todas as regras que a janela conhece (`review.rule.<id>`, `focus.ts`): a de cada ponto a melhorar
/// (métricas e momentos) e a de cada causa de morte (`DeathTag::id`).
pub(crate) const RULES: [&str; 20] = [
    "cs",
    "damage",
    "deaths",
    "kp",
    "vision",
    "earlyDeaths",
    "objectiveDeaths",
    "caught",
    "costlyDeath",
    "thrown",
    "farmDrop",
    "controlWards",
    "laneGold",
    "laneCs",
    "behind",
    "beforeObjective",
    "revenge",
    "firstInFight",
    "overextended",
    "greedy",
];

/// O id de uma regra guardada como texto (`Facts::focus`); `None` se a janela não a conhece.
pub(crate) fn rule_id(s: &str) -> Option<&'static str> {
    RULES.iter().copied().find(|r| *r == s)
}

/// Os pontos da fase de rotas e das mortes que se repetem nas suas últimas partidas do Rift com os
/// fatos (sem refeitas, as mais novas primeiro), pelas mesmas regras de `moments`: das que contam,
/// as `HABIT_GAMES` primeiras (o plano da seleção passa as de uma rota ou as 20 anteriores; com o
/// nome `recurring`, o histórico inteiro). Só você contra você mesmo; do mais frequente para o menos.
pub(crate) fn habits<'a>(lines: impl IntoIterator<Item = &'a Line>) -> Vec<Habit> {
    let mut out: Vec<Habit> = tally(lines)
        .into_iter()
        .filter(|h| h.games >= HABIT_MIN && h.games * 3 >= h.total)
        .collect();
    out.sort_by_key(|h| std::cmp::Reverse(h.games));
    out
}

/// Em quantas partidas cada regra disparou e em quantas ela vale, sem corte (na ordem das regras).
pub(crate) fn tally<'a>(lines: impl IntoIterator<Item = &'a Line>) -> Vec<Habit> {
    let recent: Vec<(Option<usize>, &Facts)> = lines
        .into_iter()
        .filter(|l| l.counts())
        .filter_map(|l| Some((l.lane_index(), l.facts()?)))
        .take(HABIT_GAMES)
        .collect();
    HABIT_RULES
        .into_iter()
        .map(|(id, rule)| {
            let fired: Vec<bool> = recent.iter().filter_map(|(l, f)| rule(*l, f)).collect();
            Habit {
                id,
                games: fired.iter().filter(|x| **x).count(),
                total: fired.len(),
            }
        })
        .collect()
}
