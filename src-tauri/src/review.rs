//! Análise de uma partida terminada: os seus números contra o campeão no próximo elo (lolalytics),
//! contra o oponente de rota e contra as suas próprias médias; a chance de vitória ao longo da
//! partida, as viradas, as suas mortes e o que dava para ter feito melhor.
//!
//! Só estatística (nada de LLM): cada ponto vem de uma regra com corte fixo, abaixo. Nada de nota,
//! ranking ou MMR próprios (proibido pela Riot), e os outros jogadores são só o campeão.
//!
//! Ficaram de fora, de propósito, sinais que não anteciparam resultado pior na calibração do
//! lol-review (2.918 decisões): ouro parado na mochila e vida baixa, por exemplo.

use crate::game::{Game, Kill, MIRROR, Objective, Player, RIFT_MAP, Spot, Zone, lane_name, zone};
use crate::lola::averages::{Reference, Stat};
use crate::profile::{Line, LpChange, Usual};
use crate::progress::Facts;
use crate::scout::LANES;
use crate::versus;
use crate::winprob::{self, Shift};
use serde::{Deserialize, Serialize};

/// Melhor ou pior que a comparação por esta fração já conta como diferença.
const MARGIN: f64 = 0.12;
/// Quem está a menos que isto (unidades do jogo) de uma morte estava por perto.
const NEAR: f64 = 2500.0;
/// Um objetivo que o inimigo pega até este tempo depois da sua morte (ms).
const AFTER_DEATH: i64 = 60_000;
/// Janela das viradas (ms) e a menor variação da chance de vitória que conta.
const SWING: i64 = 90_000;
const MIN_SWING: f64 = 0.08;
const MAX_TIPS: usize = 5;
const MAX_HIGHLIGHTS: usize = 3;
/// Pontos que falam das mesmas mortes (no máximo `MAX_DEATH_TIPS` deles na lista).
const DEATH_TIPS: [&str; 5] = [
    "deaths",
    "costlyDeath",
    "earlyDeaths",
    "objectiveDeaths",
    "caught",
];
const MAX_DEATH_TIPS: usize = 3;

// ----- Cortes da fase de rotas e das mortes: valem na partida (`moments`) e nos hábitos -----
// (`recurring`), pelas funções abaixo, para os dois nunca contarem diferente. Um por rota, na ordem
// de `LANES` (topo, selva, meio, atirador, suporte): quarto de cima de cada rota em 173 ranqueadas
// (os 10 jogadores de cada uma), `lol calibrate lanes` do lol-review em 2026-12-10. Sem rota, o meio.

/// Mortes antes deste tempo (ms) são cedo.
const EARLY: i64 = 15 * 60_000;
/// Mortes cedo que já são um ponto: o inteiro cujo "≥" fica mais perto do quarto de cima (≥ p75
/// marcaria uns 40%). O caçador, que roda o mapa, com uma a menos.
const EARLY_DEATHS: [usize; 5] = [4, 3, 4, 4, 4];
/// Emboscadas/pegas numa partida que já são um ponto.
const CAUGHT: usize = 2;
/// Diferença com o oponente de rota (p75 da diferença absoluta): ouro aos 15 e CS aos 10. O CS do
/// suporte não conta (a diferença é de poucas tropas e não diz nada da rota).
const LANE_GOLD: [i64; 5] = [2000, 1300, 1600, 1700, 850];
const LANE_CS: [Option<i64>; 5] = [Some(23), Some(21), Some(17), Some(17), None];
/// Sem rota (`Player::lane` = `None`), os cortes do meio.
const MIDDLE: usize = 2;
/// Hábitos: das últimas `HABIT_GAMES` partidas do Rift com os fatos, o ponto que aparece em pelo
/// menos `HABIT_MIN` delas e em um terço das que contam.
pub(crate) const HABIT_GAMES: usize = 20;
const HABIT_MIN: usize = 3;

/// O corte da rota numa tabela por `LANES`.
fn by_lane<T: Copy>(table: &[T; 5], lane: Option<usize>) -> T {
    table[lane.filter(|l| *l < table.len()).unwrap_or(MIDDLE)]
}

fn early_deaths(n: usize, lane: Option<usize>) -> bool {
    n >= by_lane(&EARLY_DEATHS, lane)
}

fn lane_gold(lane: Option<usize>) -> i64 {
    by_lane(&LANE_GOLD, lane)
}

/// O corte do CS aos 10 contra o oponente (`None` = não vale para a rota: o suporte).
fn lane_cs(lane: Option<usize>) -> Option<i64> {
    by_lane(&LANE_CS, lane)
}

fn caught_often(n: usize) -> bool {
    n >= CAUGHT
}

/// A diferença com o oponente já conta (para cima ou para baixo).
fn lane_gap(diff: f64, cut: i64) -> bool {
    diff.abs() >= cut as f64
}

// ----- O custo de cada morte (estimado: a timeline do cliente não traz o ouro dos eventos) -----

/// Outro abate até este tempo (ms) e distância de uma morte = briga, não uma pega.
const FIGHT_TIME: i64 = 15_000;
const FIGHT_NEAR: f64 = 3000.0;
/// Torre sua que cai até `AFTER_DEATH` depois de uma morte e até esta distância dela.
const TOWER_NEAR: f64 = 4500.0;
/// Fim da fase de rotas: antes, dois ou mais inimigos sem briga em volta é emboscada; depois, pega.
const LANING: i64 = 14 * 60_000;
/// Ouro de uma torre para quem derruba (a externa: 250 a quem bate + 50 para cada um, wiki em
/// 2026-12; as outras ficam perto).
const TOWER_GOLD: i64 = 500;
/// Volta da base até onde morreu: velocidade média (unidades/s, com botas) e o máximo que se conta.
const WALK: f64 = 400.0;
const MAX_WALK: f64 = 40.0;
/// Tempo de morte (s) por nível, antes do acréscimo pelo tempo de partida (wiki, 2026-12).
const BRW: [f64; 18] = [
    10.0, 10.0, 12.0, 12.0, 14.0, 16.0, 20.0, 25.0, 28.0, 32.5, 35.0, 37.5, 40.0, 42.5, 45.0, 47.5,
    50.0, 52.5,
];
/// A partir deste custo na chance de vitória a morte vira o ponto "a que mais custou".
const COSTLY: f64 = 0.03;
/// Um ponto de custo vale `CHANCE_WEIGHT` × a chance perdida na hora de escolher o que mostrar
/// (5% ≈ o peso de uma métrica bem abaixo da comparação).
const CHANCE_WEIGHT: f64 = 8.0;

/// Valor de um abate (regra desde o 14.21, sem sequências): 300 até o nível 6 e 10 a mais por nível
/// depois; +100 no primeiro da partida; com assistência, mais a metade (dividida entre quem ajudou).
/// Sem o acúmulo pelo ouro ganho, que a timeline do cliente não traz.
fn bounty(level: i64, first: bool, assisted: bool) -> i64 {
    let base = 300 + 10 * (level - 6).clamp(0, 12);
    base + if first { 100 } else { 0 } + if assisted { base / 2 } else { 0 }
}

/// Tempo morto (s) no nível `level` aos `t` ms (wiki, 2026-12: o acréscimo começa aos 15 min, sobe a
/// cada meio minuto e para em 50%).
fn death_timer(level: i64, t: i64) -> f64 {
    let m = t as f64 / 60_000.0;
    let halves = |from: f64| (2.0 * (m - from)).ceil();
    let extra = if m < 15.0 {
        0.0
    } else if m < 30.0 {
        halves(15.0) * 0.425
    } else if m < 45.0 {
        12.75 + halves(30.0) * 0.3
    } else {
        21.75 + halves(45.0) * 1.45
    };
    BRW[(level.clamp(1, 18) - 1) as usize] * (1.0 + extra.min(50.0) / 100.0)
}

/// Ouro médio de uma tropa aos `t` ms (a onda com a bala de canhão a cada 3 ondas, depois a cada 2 e,
/// dos 25 min em diante, em todas; wiki, 2026-12).
fn minion_gold(t: i64) -> f64 {
    match t / 60_000 {
        ..14 => 20.0,
        14..25 => 21.0,
        _ => 24.0,
    }
}

/// Fonte do time (onde se renasce).
fn fountain(team: i64) -> (f64, f64) {
    if team == 100 {
        (400.0, 400.0)
    } else {
        (14_400.0, 14_400.0)
    }
}

/// CS por minuto do jogador nos 5 minutos antes de `t`.
fn cs_rate(g: &Game, i: usize, t: i64) -> f64 {
    let at = |t: i64| g.frames.partition_point(|f| f.t <= t).checked_sub(1);
    let (Some(b), Some(a)) = (at(t), at(t - 300_000).or(Some(0))) else {
        return 0.0;
    };
    let (a, b) = (&g.frames[a], &g.frames[b]);
    if b.t - a.t < 60_000 {
        return 0.0;
    }
    (b.spots[i].cs - a.spots[i].cs).max(0) as f64 / ((b.t - a.t) as f64 / 60_000.0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Verdict {
    Good,
    Even,
    Bad,
}

/// Um número seu e com o que se compara (o que não existe vem `None`).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Metric {
    pub id: &'static str,
    pub mine: f64,
    /// Campeão na lane no próximo elo.
    pub reference: Option<f64>,
    pub opponent: Option<f64>,
    /// Suas partidas recentes.
    pub usual: Option<f64>,
    pub lower_better: bool,
    /// Contra a referência; sem ela, contra a sua média; sem as duas, contra o oponente.
    pub verdict: Option<Verdict>,
}

/// Um ponto a melhorar (ou um destaque). O texto é da janela (`review.tip.<id>`), com estes números.
#[derive(Debug, Clone, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Tip {
    pub id: &'static str,
    pub value: f64,
    /// Com o que se compara.
    pub target: f64,
    /// "reference", "usual" ou "opponent" ("" = o ponto não é uma comparação).
    pub against: &'static str,
    /// Momentos da partida (ms).
    pub times: Vec<i64>,
    /// Ouro que isto rendeu (+) ou custou (−), estimado.
    pub gold: Option<f64>,
    /// Quanto mexeu na chance de vitória (0–1; negativo = custou), pelo modelo do `winprob`.
    pub chance: Option<f64>,
    #[serde(skip)]
    weight: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    pub champion: i64,
    pub lane: &'static str,
    pub ally: bool,
    pub me: bool,
    pub level: i64,
    pub kills: i64,
    pub deaths: i64,
    pub assists: i64,
    pub cs: i64,
    pub gold: i64,
    pub damage: i64,
    pub vision: i64,
    pub items: Vec<i64>,
    pub spells: [i64; 2],
    pub keystone: i64,
    pub sub_style: i64,
    /// Participação nos abates do time, 0–1.
    pub kp: f64,
    pub taken: i64,
    pub mitigated: i64,
    pub heal: i64,
    pub physical: i64,
    pub magic: i64,
    pub true_damage: i64,
    pub spree: i64,
    pub multi: i64,
    pub cc: i64,
    pub wards: i64,
    pub wards_killed: i64,
    pub control_wards: i64,
    pub gold_spent: i64,
    pub objectives: i64,
    pub turrets: i64,
    pub series: Series,
}

/// Um jogador ao longo da partida: um valor por ponto do gráfico (`Review::points`).
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Series {
    pub gold: Vec<i64>,
    pub cs: Vec<i64>,
    pub level: Vec<i64>,
}

/// Um ponto do gráfico (um por minuto).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Point {
    pub t: i64,
    /// Chance de vitória do seu time (`None` fora do Summoner's Rift).
    pub win: Option<f64>,
    /// Ouro do seu time menos o do outro.
    pub team_gold: i64,
    /// Seu ouro menos o do oponente de rota.
    pub lane_gold: Option<i64>,
    /// CS da média do elo neste ponto (só no Summoner's Rift, com a média): o total da partida
    /// pela forma da curva da rota (`versus::cs_along`); sem rota, a regra por duração.
    pub reference_cs: Option<f64>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Mark {
    pub t: i64,
    pub kind: Objective,
    pub ally: bool,
}

/// Que tipo de morte foi, pelo que aconteceu em volta (`FIGHT_TIME`, `FIGHT_NEAR`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DeathKind {
    /// Um inimigo só, sem outra morte em volta.
    Solo,
    /// Dois ou mais, sem briga em volta, na fase de rotas.
    Ganked,
    /// Dois ou mais, sem briga em volta, depois da fase de rotas.
    Caught,
    /// Briga pequena: outras mortes em volta.
    Skirmish,
    /// Três ou mais inimigos numa briga, ou quatro mortes ou mais em volta.
    Teamfight,
    /// Torre, tropa ou monstro.
    Executed,
}

/// A causa de uma morte, pelo que a timeline mostra (uma morte pode ter várias ou nenhuma). Pedido
/// do usuário em 2026-12-10, de pesquisa com coaches: o que ensina é a causa, não a contagem. A
/// ordem da declaração é a do desempate (`focus`, `history::plan`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DeathTag {
    /// Quem matou estava bem à frente em nível ou ouro.
    Behind,
    /// O inimigo pegou um monstro épico logo depois.
    BeforeObjective,
    /// Morreu de novo logo depois de renascer, no mesmo lugar ou para o mesmo campeão.
    Revenge,
    /// A primeira do seu time numa briga.
    FirstInFight,
    /// Do lado inimigo do mapa, sem aliado por perto.
    Overextended,
    /// Com muito ouro no bolso, sem voltar para gastar.
    Greedy,
}

impl DeathTag {
    pub const ALL: [Self; 6] = [
        Self::Behind,
        Self::BeforeObjective,
        Self::Revenge,
        Self::FirstInFight,
        Self::Overextended,
        Self::Greedy,
    ];

    /// O nome da janela (o mesmo do serde).
    pub fn id(self) -> &'static str {
        match self {
            Self::Behind => "behind",
            Self::BeforeObjective => "beforeObjective",
            Self::Revenge => "revenge",
            Self::FirstInFight => "firstInFight",
            Self::Overextended => "overextended",
            Self::Greedy => "greedy",
        }
    }
}

// ----- Cortes das etiquetas de cada morte (`DeathTag`). **Não calibrados** (2026-12-10): são o
// ponto de partida, escolhidos pela regra do jogo e pelo que os coaches descrevem; recalibrar com
// o lol-review quando houver partidas com `currentGold` o bastante. -----

/// `behind`: quem deu o abate tinha pelo menos isto de níveis a mais (2 níveis = uma habilidade e
/// uns pontos a mais, a luta já começa perdida)...
const BEHIND_LEVELS: i64 = 2;
/// ... ou isto de ouro total a mais (≈ um item grande inteiro).
const BEHIND_GOLD: i64 = 1500;
/// `beforeObjective`: monstro épico do inimigo até este tempo (ms) depois da morte (o `lost` olha
/// 60 s; aqui também conta a morte que abriu a janela do objetivo, um pouco antes dele nascer).
const BEFORE_OBJECTIVE: i64 = 90_000;
/// `beforeObjective`: morrer na própria briga do objetivo (perto dele e logo antes) não é "antes de
/// objetivo": isso já é o `lost`. Conta a morte a mais de `OBJECTIVE_NEAR` dele ou a pelo menos
/// `OBJECTIVE_SETUP` antes (o time ficou com um a menos para preparar). Na calibração com as 217
/// mortes do usuário (2026-12-10), sem essa exceção a etiqueta pegava 32% delas.
const OBJECTIVE_NEAR: f64 = 3000.0;
const OBJECTIVE_SETUP: i64 = 30_000;
/// `revenge`: morte até este tempo (ms) depois de renascer da anterior (90 s pegava as lutas de
/// time que se repetem no fim da partida: 26% das mortes do usuário)...
const REVENGE_TIME: i64 = 60_000;
/// ... a até esta distância (unidades do mapa) dela, ou para um campeão que estava na anterior.
const REVENGE_NEAR: f64 = 3000.0;
/// `overextended`: tamanho do mapa (o meio é a diagonal `x + y = MAP`) e quanto passar dela para
/// contar como lado inimigo (a meia largura do rio em `game::zone`: passou do rio).
const MAP: f64 = 14870.0;
const ENEMY_SIDE_MARGIN: f64 = 1300.0;
/// `greedy`: ouro no bolso que já compra um componente grande (os de 1.100 a 1.300).
pub(crate) const GREEDY_GOLD: i64 = 1300;
/// `greedy`: o quadro com o ouro no bolso vale até este tempo (ms) antes da morte.
const GREEDY_FRAME: i64 = 60_000;

/// `behind`: quem matou (`killer`, no quadro antes da morte) estava 2+ níveis ou 1.500 de ouro à
/// frente de você (`me`).
fn behind(me: &Spot, killer: &Spot) -> bool {
    killer.level >= me.level + BEHIND_LEVELS || killer.gold >= me.gold + BEHIND_GOLD
}

/// `beforeObjective`: o inimigo do time `team` pegou um monstro épico até 90 s depois de `t`, e a
/// morte (em `x`, `y`) não foi na briga dele: longe do objetivo ou 30 s ou mais antes. Objetivo sem
/// posição (0, 0) vale só pelo tempo.
fn before_objective(t: i64, x: f64, y: f64, team: i64, objectives: &[crate::game::Taken]) -> bool {
    objectives.iter().any(|o| {
        let ahead = o.t - t;
        let placed = o.x != 0.0 || o.y != 0.0;
        let far = placed && (o.x - x).hypot(o.y - y) > OBJECTIVE_NEAR;
        o.kind.epic()
            && o.team != team
            && (0..=BEFORE_OBJECTIVE).contains(&ahead)
            && (far || ahead >= OBJECTIVE_SETUP)
    })
}

/// `revenge`: `d` veio até 60 s depois de renascer da morte `prev` (renascer = o tempo dela mais o
/// tempo morto no nível dela), fora de uma luta de time (a que o time inteiro foi junto não é
/// vingança), e no mesmo lugar (até 3.000 u) ou para um campeão que estava nela.
fn revenge(prev: &Death, d: &Death) -> bool {
    let back = prev.t + (death_timer(prev.level, prev.t) * 1000.0).round() as i64;
    let soon = d.t > prev.t && d.t - back < REVENGE_TIME && d.kind != DeathKind::Teamfight;
    let same_place = (d.x - prev.x).hypot(d.y - prev.y) <= REVENGE_NEAR;
    let same_foe = d.killers.iter().any(|c| prev.killers.contains(c));
    soon && (same_place || same_foe)
}

/// `firstInFight`: numa briga (escaramuça ou luta de time), ninguém (de nenhum time) tinha morrido
/// nela antes: você abriu a briga morrendo (`earlier` = mortes em volta antes desta). Contar só as
/// do seu time marcava também quem morre depois de o inimigo já ter perdido alguém (43% das mortes
/// do usuário na calibração de 2026-12-10).
fn first_in_fight(kind: DeathKind, earlier: usize) -> bool {
    matches!(kind, DeathKind::Skirmish | DeathKind::Teamfight) && earlier == 0
}

/// `overextended`: morte por campeões, sem aliado por perto, no lado inimigo do mapa do ponto de
/// vista do time `team`: selva ou base inimiga, ou além do rio na diagonal (espelhada no vermelho).
fn overextended(kind: DeathKind, allies: usize, x: f64, y: f64, team: i64) -> bool {
    let (sx, sy) = if team == 100 {
        (x, y)
    } else {
        (MIRROR.0 - x, MIRROR.1 - y)
    };
    let enemy_side = matches!(zone(x, y, team), Zone::EnemyJungle | Zone::EnemyBase)
        || sx + sy > MAP + ENEMY_SIDE_MARGIN;
    allies == 0 && kind != DeathKind::Executed && enemy_side
}

/// `greedy`: 1.300 ou mais de ouro no bolso (sem o dado, nunca).
fn greedy(gold: Option<i64>) -> bool {
    gold.is_some_and(|g| g >= GREEDY_GOLD)
}

/// O ouro no bolso do jogador `i` no último quadro até `t`, se ele é de até 60 s antes.
fn pocket(g: &Game, i: usize, t: i64) -> Option<i64> {
    let n = g.frames.partition_point(|f| f.t <= t);
    let f = g.frames.get(n.checked_sub(1)?)?;
    (t - f.t <= GREEDY_FRAME)
        .then(|| f.spots[i].current_gold)
        .flatten()
}

/// O ouro que uma morte entregou ou fez perder (estimado).
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Loss {
    /// Valor do abate, com a metade da assistência.
    pub kill: i64,
    /// Tropas que ficaram sem você (morto e voltando, pelo seu ritmo antes) e o ouro delas.
    pub cs: f64,
    pub cs_gold: i64,
    /// Torres suas que caíram perto até 60 s depois.
    pub towers: usize,
    pub tower_gold: i64,
    /// Aliados mortos perto logo depois (até 15 s) e o valor dos abates deles.
    pub allies: usize,
    pub allies_gold: i64,
    pub total: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Death {
    pub t: i64,
    pub zone: Zone,
    /// Onde (unidades do mapa, 0–14870, o azul embaixo à esquerda).
    pub x: f64,
    pub y: f64,
    pub kind: DeathKind,
    pub level: i64,
    /// Campeões que participaram (quem matou primeiro); vazio = torre, tropa ou monstro.
    pub killers: Vec<i64>,
    /// Aliados por perto (estimado pelas posições de cada minuto).
    pub allies: usize,
    /// Emboscada ou pega: dois ou mais inimigos e nenhuma briga em volta.
    pub caught: bool,
    /// Monstro épico que o inimigo pegou logo depois.
    pub lost: Option<Objective>,
    pub loss: Loss,
    /// Quanto a morte mexeu na chance de vitória, 60 s depois: a do jeito que foi menos a sem ela
    /// (sem o ouro de `loss`, os abates e o que o inimigo pegou). Negativo = custou.
    pub chance: f64,
    /// As causas (na ordem de `DeathTag`); vazio = nenhuma das regras.
    pub tags: Vec<DeathTag>,
    /// Ouro no bolso no último quadro (até 60 s antes); `None` sem o `currentGold` na timeline.
    pub gold: Option<i64>,
}

/// Uma virada: a chance de vitória do seu time antes e depois, e o que aconteceu no meio.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Swing {
    pub from: i64,
    pub to: i64,
    pub before: f64,
    pub after: f64,
    pub kills: usize,
    pub deaths: usize,
    pub died: bool,
    pub taken: Vec<Objective>,
    pub lost: Vec<Objective>,
}

/// Objetivos e abates de um time.
#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Side {
    pub kills: i64,
    pub gold: i64,
    pub towers: usize,
    pub dragons: usize,
    pub barons: usize,
    pub heralds: usize,
    pub grubs: usize,
    pub bans: Vec<i64>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Review {
    pub id: i64,
    pub queue: i64,
    pub rift: bool,
    pub created: i64,
    /// Segundos.
    pub duration: i64,
    pub patch: String,
    pub win: bool,
    /// Você no time azul (a base embaixo à esquerda no mapa das mortes).
    pub blue: bool,
    pub champion: i64,
    pub lane: &'static str,
    pub opponent: i64,
    pub lp: Option<LpChange>,
    pub reference: Option<Reference>,
    /// Partidas na sua média (0 = sem média).
    pub usual_games: usize,
    pub metrics: Vec<Metric>,
    pub tips: Vec<Tip>,
    pub highlights: Vec<Tip>,
    pub points: Vec<Point>,
    pub marks: Vec<Mark>,
    pub kills: Vec<i64>,
    pub deaths: Vec<Death>,
    pub swings: Vec<Swing>,
    pub rows: Vec<Row>,
    pub mine: Side,
    pub theirs: Side,
    /// Pontos que se repetem nas suas últimas partidas (`recurring`; a janela marca os que
    /// aparecem também nesta). Preenchido por quem tem o histórico (`career::review`).
    pub recurring: Vec<Habit>,
    /// Um ponto só em destaque, com a regra para a próxima partida (`focus`); `None` sem pontos
    /// a melhorar.
    pub focus: Option<Focus>,
    /// Em derrota no Rift: a fase em que o ouro do time mais caiu (`lost_phase`).
    pub lost_phase: Option<LostPhase>,
    /// Objetivos e lutas sem você (`missed`; só no Rift).
    pub missed: Vec<Missed>,
    /// Até 3 momentos para rever no replay (`replay`; só no Rift) e se a partida ficou em aberto
    /// (`close`).
    pub replay: Vec<Moment>,
    pub close: bool,
    /// A regra que você levou para a partida e se ela foi cumprida (`history::game_rule`).
    /// Preenchido por quem tem o histórico (`career::review`), como `recurring`.
    pub rule: Option<crate::history::RuleCheck>,
}

/// O ponto que mais custou na partida e a regra (gatilho → ação, texto da janela em
/// `review.rule.<rule>`) para a próxima.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Focus {
    /// O id do ponto (`Tip::id`).
    pub tip: &'static str,
    /// O id do ponto ou, se ele é sobre mortes e uma causa se repete nelas, a da causa (`DeathTag`).
    pub rule: &'static str,
    /// Os momentos do ponto (ms); para a métrica de mortes, todas as suas.
    pub times: Vec<i64>,
}

/// Uma causa que aparece em pelo menos tantas mortes de um ponto vira a regra do foco.
const FOCUS_TAG_MIN: usize = 2;

/// O foco: o primeiro de `tips` (já na ordem de `top`). Se ele é sobre mortes (`DEATH_TIPS`) e uma
/// causa aparece em 2 ou mais das mortes dele (as de `times`; para a métrica `deaths`, todas), a
/// regra é a causa mais comum (empate: a ordem de `DeathTag`); senão, a do próprio ponto.
pub(crate) fn focus(tips: &[Tip], deaths: &[Death]) -> Option<Focus> {
    let tip = tips.first()?;
    let mut out = Focus {
        tip: tip.id,
        rule: tip.id,
        times: tip.times.clone(),
    };
    if !DEATH_TIPS.contains(&tip.id) {
        return Some(out);
    }
    let mine: Vec<&Death> = if tip.id == "deaths" {
        out.times = deaths.iter().map(|d| d.t).collect();
        deaths.iter().collect()
    } else {
        deaths.iter().filter(|d| tip.times.contains(&d.t)).collect()
    };
    let mut best: Option<(DeathTag, usize)> = None;
    for tag in DeathTag::ALL {
        let n = mine.iter().filter(|d| d.tags.contains(&tag)).count();
        if best.is_none_or(|(_, b)| n > b) {
            best = Some((tag, n));
        }
    }
    if let Some((tag, _)) = best.filter(|(_, n)| *n >= FOCUS_TAG_MIN) {
        out.rule = tag.id();
    }
    Some(out)
}

// ----- Onde a partida foi perdida, o que aconteceu sem você e o que rever no replay (fase 3 do
// plano de análises, pedido do usuário em 2026-12-10, de pesquisa com coaches). **Não calibrados**
// (2026-12-10): pontos de partida pela regra do jogo; recalibrar com as partidas reais. -----

/// Fim do meio de jogo (ms): as rotas vão até `LANING` (14 min), o meio até aqui, o fim depois.
const MID_END: i64 = 25 * 60_000;
/// Objetivo épico do inimigo "sem você": você vivo a mais que isto (unidades do mapa) dele.
const MISSED_FAR: f64 = 5000.0;
/// Monstros do mesmo tipo pegos até este tempo (ms) um do outro são o mesmo objetivo: o cliente manda
/// uma morte por larva do Vazio, e um ninho virava 3 "objetivos sem você" (na partida do usuário de
/// 2026-12-10, 3 dos 6).
const SAME_OBJECTIVE: i64 = 60_000;
/// Luta "sem você": você vivo, fora dela e a mais que isto do centro dela.
const MISSED_FIGHT: f64 = 3000.0;
/// Uma luta: pelo menos tantas mortes (de qualquer time), cada uma a até `FIGHT_TIME` e
/// `FIGHT_NEAR` de outra da mesma luta.
const FIGHT_MIN: usize = 3;
/// A luta que mais custou só entra no roteiro se tirou pelo menos isto da chance de vitória
/// (a chance logo antes da primeira morte contra a de `FIGHT_TIME` depois da última).
const FIGHT_COST: f64 = 0.03;
/// Dois momentos do roteiro a menos que isto (ms) um do outro são o mesmo: fica o primeiro da lista.
const REPLAY_SAME: i64 = 30_000;
/// "Boa para rever": a chance de vitória do seu time entre `CLOSE_LOW` e `CLOSE_HIGH` em pelo
/// menos `CLOSE_SHARE` dos pontos (a partida ficou em aberto, decidida por detalhes).
const CLOSE_LOW: f64 = 0.35;
const CLOSE_HIGH: f64 = 0.65;
const CLOSE_SHARE: f64 = 0.6;

/// Fase da partida: rotas (0–14 min), meio (14–25) e fim (25+).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GamePhase {
    Early,
    Mid,
    Late,
}

impl GamePhase {
    /// Na ordem do tempo (é a do desempate).
    pub const ALL: [Self; 3] = [Self::Early, Self::Mid, Self::Late];

    /// Começo e fim (ms).
    fn span(self) -> (i64, i64) {
        match self {
            Self::Early => (0, LANING),
            Self::Mid => (LANING, MID_END),
            Self::Late => (MID_END, i64::MAX),
        }
    }
}

/// Em derrota: a fase em que o ouro do time mais caiu e quanto (negativo; sem queda em nenhuma, a
/// variação da fase em que a chance de vitória mais caiu, que é ≥ 0).
#[derive(Debug, Clone, Copy, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LostPhase {
    pub phase: GamePhase,
    pub gold: i64,
}

/// Onde a partida foi perdida (só em derrota, `win` = falso): por fase, quanto o ouro do time
/// (`Point::team_gold`, do seu lado) mudou do começo ao fim dela (o ponto mais novo até cada
/// limite); a de maior queda. Sem queda em nenhuma (perdeu à frente no ouro), a fase em que a
/// chance de vitória mais caiu; sem isso também, nada. Empate: a fase mais cedo.
pub(crate) fn lost_phase(points: &[Point], win: bool) -> Option<LostPhase> {
    if win {
        return None;
    }
    let end = points.last()?.t;
    let at = |t: i64| points.iter().rev().find(|p| p.t <= t);
    let phases: Vec<(GamePhase, i64, Option<f64>)> = GamePhase::ALL
        .into_iter()
        .filter_map(|phase| {
            let (from, to) = phase.span();
            if end <= from {
                return None;
            }
            let (a, b) = (at(from)?, at(to.min(end))?);
            let win = b.win.zip(a.win).map(|(b, a)| b - a);
            Some((phase, b.team_gold - a.team_gold, win))
        })
        .collect();
    let by_gold = phases
        .iter()
        .filter(|p| p.1 < 0)
        .min_by_key(|p| p.1)
        .map(|p| (p.0, p.1));
    let by_chance = || {
        phases
            .iter()
            .filter_map(|p| Some((p.0, p.1, p.2.filter(|d| *d < 0.0)?)))
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|p| (p.0, p.1))
    };
    by_gold
        .or_else(by_chance)
        .map(|(phase, gold)| LostPhase { phase, gold })
}

/// `lost_phase` de uma partida, sem a referência do elo (para os fatos, `progress::facts`).
pub(crate) fn game_lost_phase(g: &Game, me: usize) -> Option<GamePhase> {
    if g.map != RIFT_MAP {
        return None;
    }
    lost_phase(&points(g, me, None), g.players[me].win).map(|l| l.phase)
}

/// O que aconteceu sem você: um objetivo épico que o inimigo pegou ou uma luta do seu time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MissedKind {
    Objective,
    Fight,
}

/// Algo que aconteceu sem você (`missed`): no `t` (ms) do objetivo ou da primeira morte da luta,
/// com você morto (`dead`, `distance` = 0) ou longe (`distance` em unidades do mapa).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Missed {
    pub t: i64,
    pub kind: MissedKind,
    pub objective: Option<Objective>,
    pub dead: bool,
    pub distance: i64,
}

/// As lutas da partida: grupos de mortes (de qualquer time; `g.kills` em ordem de tempo), cada uma a
/// até `FIGHT_TIME` e `FIGHT_NEAR` de outra do mesmo grupo, com pelo menos `FIGHT_MIN`. Índices em
/// `g.kills`, na ordem do tempo.
pub(crate) fn fights(g: &Game) -> Vec<Vec<usize>> {
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for (i, k) in g.kills.iter().enumerate() {
        let close = |j: &usize| {
            let o = &g.kills[*j];
            (k.t - o.t).abs() <= FIGHT_TIME && (k.x - o.x).hypot(k.y - o.y) <= FIGHT_NEAR
        };
        match groups.iter_mut().find(|c| c.iter().any(close)) {
            Some(c) => c.push(i),
            None => groups.push(vec![i]),
        }
    }
    groups.retain(|c| c.len() >= FIGHT_MIN);
    groups
}

/// Você estava morto em `t` (ms): entre uma morte sua e o renascer (tempo morto do nível dela).
fn dead_at(g: &Game, me: usize, t: i64) -> bool {
    g.kills.iter().filter(|k| k.victim == me).any(|k| {
        let level = g.spot_before(me, k.t).map_or(1, |s| s.level.max(1));
        let back = k.t + (death_timer(level, k.t) * 1000.0).round() as i64;
        (k.t..back).contains(&t)
    })
}

/// Objetivos épicos que o inimigo pegou e lutas do seu time sem você, em ordem de tempo:
/// - objetivo: você morto (`dead_at`) ou vivo a mais de `MISSED_FAR` dele (posição estimada pelos
///   quadros, `Game::position`; objetivo sem posição só conta com você morto);
/// - luta (`fights`): com alguém do seu time, sem você entre quem matou, morreu ou ajudou, você vivo
///   na primeira morte e a mais de `MISSED_FIGHT` do centro dela (a média das mortes).
pub(crate) fn missed(g: &Game, me: usize) -> Vec<Missed> {
    let team = g.players[me].team;
    let mut out = Vec::new();
    // Um ninho de larvas vem como uma morte por larva: conta uma vez (a primeira), como os outros.
    let mut last: Option<(Objective, i64)> = None;
    for o in g
        .objectives
        .iter()
        .filter(|o| o.kind.epic() && o.team != team)
    {
        let same_nest = last.is_some_and(|(k, t)| k == o.kind && o.t - t <= SAME_OBJECTIVE);
        last = Some((o.kind, o.t));
        if same_nest {
            continue;
        }
        let dead = dead_at(g, me, o.t);
        let placed = o.x != 0.0 || o.y != 0.0;
        let distance = if dead {
            0.0
        } else if let Some((x, y)) = g.position(me, o.t).filter(|_| placed) {
            (x - o.x).hypot(y - o.y)
        } else {
            continue;
        };
        if dead || distance > MISSED_FAR {
            out.push(Missed {
                t: o.t,
                kind: MissedKind::Objective,
                objective: Some(o.kind),
                dead,
                distance: distance.round() as i64,
            });
        }
    }
    for c in fights(g) {
        let kills: Vec<&Kill> = c.iter().map(|i| &g.kills[*i]).collect();
        let with_me = kills
            .iter()
            .any(|k| k.victim == me || k.killer == Some(me) || k.assists.contains(&me));
        let ours = kills
            .iter()
            .any(|k| ally(g, me, k.victim) || k.killer.is_some_and(|i| ally(g, me, i)));
        let t = kills[0].t;
        if with_me || !ours || dead_at(g, me, t) {
            continue;
        }
        let n = kills.len() as f64;
        let (cx, cy) = (
            kills.iter().map(|k| k.x).sum::<f64>() / n,
            kills.iter().map(|k| k.y).sum::<f64>() / n,
        );
        let Some((x, y)) = g.position(me, t) else {
            continue;
        };
        let distance = (x - cx).hypot(y - cy);
        if distance > MISSED_FIGHT {
            out.push(Missed {
                t,
                kind: MissedKind::Fight,
                objective: None,
                dead: false,
                distance: distance.round() as i64,
            });
        }
    }
    out.sort_by_key(|m| m.t);
    out
}

/// Um momento para rever no replay do cliente.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum MomentKind {
    FirstDeath,
    FirstObjectiveLost,
    CostliestFight,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Moment {
    pub t: i64,
    pub kind: MomentKind,
}

/// O roteiro de revisão a partir dos candidatos, na ordem de prioridade: sem repetir o mesmo
/// momento (a menos de `REPLAY_SAME` de um que já entrou, fica o primeiro da lista); em ordem de tempo.
fn moments_to_watch(candidates: &[(Option<i64>, MomentKind)]) -> Vec<Moment> {
    let mut out: Vec<Moment> = Vec::new();
    for (t, kind) in candidates {
        if let Some(t) = *t
            && out.iter().all(|m| (m.t - t).abs() >= REPLAY_SAME)
        {
            out.push(Moment { t, kind: *kind });
        }
    }
    out.sort_by_key(|m| m.t);
    out
}

/// Até 3 momentos para rever no replay: a sua primeira morte, o primeiro objetivo épico que o
/// inimigo pegou e a luta (`fights`, com ou sem você) que mais tirou da chance de vitória do seu
/// time (`winprob::at` logo antes da primeira morte e `FIGHT_TIME` depois da última; só a partir de
/// `FIGHT_COST`).
pub(crate) fn replay(g: &Game, me: usize) -> Vec<Moment> {
    let team = g.players[me].team;
    let end = g.frames.last().map_or(0, |f| f.t);
    let first_death = g.kills.iter().find(|k| k.victim == me).map(|k| k.t);
    let first_lost = g
        .objectives
        .iter()
        .filter(|o| o.kind.epic() && o.team != team)
        .map(|o| o.t)
        .min();
    let costliest = fights(g)
        .iter()
        .filter_map(|c| {
            let from = g.kills[c[0]].t;
            let to = c.iter().map(|i| g.kills[*i].t).max()?;
            let after = (to + FIGHT_TIME).min(end).max(to);
            let drop = winprob::at(g, team, after) - winprob::at(g, team, from - 1);
            (drop <= -FIGHT_COST).then_some((from, drop))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(t, _)| t);
    moments_to_watch(&[
        (first_death, MomentKind::FirstDeath),
        (first_lost, MomentKind::FirstObjectiveLost),
        (costliest, MomentKind::CostliestFight),
    ])
}

/// "Boa para rever": a chance de vitória ficou entre `CLOSE_LOW` e `CLOSE_HIGH` em pelo menos
/// `CLOSE_SHARE` dos pontos com a chance (fora do Rift, nunca).
pub(crate) fn close(points: &[Point]) -> bool {
    let chances: Vec<f64> = points.iter().filter_map(|p| p.win).collect();
    let near = chances
        .iter()
        .filter(|w| (CLOSE_LOW..=CLOSE_HIGH).contains(*w))
        .count();
    !chances.is_empty() && near as f64 >= CLOSE_SHARE * chances.len() as f64
}

/// O que cada métrica pesa na hora de escolher o que mostrar.
fn weight(id: &str) -> f64 {
    match id {
        "deaths" => 1.2,
        "cs" => 1.1,
        "damage" => 0.9,
        "kp" | "vision" => 0.8,
        _ => 0.6,
    }
}

fn verdict(mine: f64, other: f64, lower_better: bool) -> Verdict {
    if other <= 0.0 {
        return Verdict::Even;
    }
    let gain = (mine / other - 1.0) * if lower_better { -1.0 } else { 1.0 };
    if gain >= MARGIN {
        Verdict::Good
    } else if gain <= -MARGIN {
        Verdict::Bad
    } else {
        Verdict::Even
    }
}

impl Metric {
    fn new(id: &'static str, mine: f64) -> Self {
        Self {
            id,
            mine,
            reference: None,
            opponent: None,
            usual: None,
            lower_better: id == "deaths",
            verdict: None,
        }
    }

    /// Com o que o veredito compara: a referência, a sua média ou o oponente, nesta ordem.
    fn base(&self) -> Option<(f64, &'static str)> {
        self.reference
            .map(|x| (x, "reference"))
            .or(self.usual.map(|x| (x, "usual")))
            .or(self.opponent.map(|x| (x, "opponent")))
    }

    fn judge(mut self) -> Self {
        // Uma morte a mais ou a menos não diz nada: a diferença precisa passar de uma.
        self.verdict = self.base().map(|(other, _)| {
            if self.id == "deaths" && (self.mine - other).abs() < 1.5 {
                Verdict::Even
            } else {
                verdict(self.mine, other, self.lower_better)
            }
        });
        self
    }

    fn tip(&self) -> Option<Tip> {
        let (target, against) = self.base()?;
        let off = if target > 0.0 {
            (self.mine / target - 1.0).abs()
        } else {
            0.0
        };
        Some(Tip {
            id: self.id,
            value: self.mine,
            target,
            against,
            weight: off.min(1.0) * weight(self.id),
            ..Default::default()
        })
    }
}

/// Quem é do mesmo time que `me`.
fn ally(g: &Game, me: usize, i: usize) -> bool {
    g.players[i].team == g.players[me].team
}

/// Soma do time do jogador (no mínimo 1, para dividir).
fn team_total(g: &Game, of: &Player, f: fn(&Player) -> i64) -> f64 {
    g.players
        .iter()
        .filter(|x| x.team == of.team)
        .map(f)
        .sum::<i64>()
        .max(1) as f64
}

/// Participação nos abates do time, 0–1.
fn kill_share(g: &Game, x: &Player) -> f64 {
    (x.kills + x.assists) as f64 / team_total(g, x, |y| y.kills)
}

fn metrics(
    g: &Game,
    me: usize,
    reference: Option<&Reference>,
    usual: Option<&Usual>,
) -> Vec<Metric> {
    let minutes = g.minutes();
    let p = &g.players[me];
    let foe = g.opponent(me).map(|i| &g.players[i]);
    let kp = |x: &Player| kill_share(g, x);
    let share = |x: &Player| x.damage as f64 / team_total(g, x, |y| y.damage);
    // Total esperado numa partida desta duração.
    let expected = |s: Stat| reference.and_then(|r| r.averages.expected(s, minutes));
    let mine = |s: Stat| usual.map(|u| u.expected(s));
    let rate = |x: Option<f64>| x.map(|x| x / minutes);
    let support = p.lane == Some(4);
    let mut out = Vec::new();
    let mut add = |id, value: &dyn Fn(&Player) -> f64, reference: Option<f64>, usual| {
        out.push(
            Metric {
                reference,
                usual,
                opponent: foe.map(value),
                ..Metric::new(id, value(p))
            }
            .judge(),
        );
    };
    // CS não é função do suporte; no ARAM as tropas são de todos.
    if !support && g.map == RIFT_MAP {
        add(
            "cs",
            &|x| x.cs as f64 / minutes,
            rate(expected(Stat::Cs)),
            rate(mine(Stat::Cs)),
        );
    }
    add(
        "gold",
        &|x| x.gold as f64 / minutes,
        rate(expected(Stat::Gold)),
        rate(mine(Stat::Gold)),
    );
    add(
        "damage",
        &|x| x.damage as f64 / minutes,
        rate(expected(Stat::Damage)),
        rate(mine(Stat::Damage)),
    );
    add(
        "deaths",
        &|x| x.deaths as f64,
        expected(Stat::Deaths),
        mine(Stat::Deaths),
    );
    add(
        "takedowns",
        &|x| (x.kills + x.assists) as f64,
        expected(Stat::Takedowns),
        mine(Stat::Takedowns),
    );
    add("kp", &kp, None, usual.and_then(|u| u.kp));
    add(
        "damageShare",
        &share,
        None,
        usual.and_then(|u| u.damage_share),
    );
    if g.map == RIFT_MAP {
        add(
            "vision",
            &|x| x.vision as f64 / minutes,
            None,
            rate(mine(Stat::Vision)),
        );
        add("objectives", &|x| x.objective_damage as f64, None, None);
        add("turrets", &|x| x.turret_damage as f64, None, None);
    }
    out
}

pub(crate) fn deaths(g: &Game, me: usize) -> Vec<Death> {
    let team = g.players[me].team;
    let end = g.frames.last().map_or(0, |f| f.t);
    let near = |a: &Kill, x: f64, y: f64, d: f64| (a.x - x).hypot(a.y - y) <= d;
    let first = g.kills.first().map(|k| k.t);
    let value = |k: &Kill| {
        let level = g.spot_before(k.victim, k.t).map_or(1, |s| s.level);
        bounty(level, Some(k.t) == first, !k.assists.is_empty())
    };
    let mut list: Vec<Death> = g
        .kills
        .iter()
        .filter(|k| k.victim == me)
        .map(|k| {
            let involved: Vec<usize> = k
                .killer
                .into_iter()
                .chain(k.assists.iter().copied())
                .filter(|i| !ally(g, me, *i))
                .collect();
            let allies = (0..g.players.len())
                .filter(|i| *i != me && ally(g, me, *i))
                .filter(|i| {
                    g.position(*i, k.t)
                        .is_some_and(|(x, y)| (x - k.x).hypot(y - k.y) <= NEAR)
                })
                .count();
            let around = g
                .kills
                .iter()
                .filter(|o| !std::ptr::eq(*o, k) && (o.t - k.t).abs() <= FIGHT_TIME)
                .filter(|o| near(o, k.x, k.y, FIGHT_NEAR))
                .count();
            let kind = match involved.len() {
                0 => DeathKind::Executed,
                n if around + 1 >= 4 || (n >= 3 && around > 0) => DeathKind::Teamfight,
                _ if around > 0 => DeathKind::Skirmish,
                1 => DeathKind::Solo,
                _ if k.t < LANING => DeathKind::Ganked,
                _ => DeathKind::Caught,
            };
            let after = |t: i64| (0..=AFTER_DEATH).contains(&(t - k.t));
            let lost = g
                .objectives
                .iter()
                .find(|o| o.kind.epic() && o.team != team && after(o.t));
            // Torres e inibidores: os dois entram na chance; só as torres no ouro.
            let buildings: Vec<_> = g
                .objectives
                .iter()
                .filter(|o| !o.kind.epic() && o.team != team && after(o.t))
                .filter(|o| (o.x - k.x).hypot(o.y - k.y) <= TOWER_NEAR)
                .collect();
            let towers = buildings
                .iter()
                .filter(|o| o.kind == Objective::Tower)
                .count();
            let fallen: Vec<&Kill> = g
                .kills
                .iter()
                .filter(|o| o.victim != me && ally(g, me, o.victim))
                .filter(|o| o.t > k.t && o.t - k.t <= FIGHT_TIME && near(o, k.x, k.y, FIGHT_NEAR))
                .collect();
            let level = g.spot_before(me, k.t).map_or(1, |s| s.level.max(1));
            let (fx, fy) = fountain(team);
            let away = death_timer(level, k.t) + ((k.x - fx).hypot(k.y - fy) / WALK).min(MAX_WALK);
            let cs = cs_rate(g, me, k.t) * away / 60.0;
            let mut loss = Loss {
                kill: if involved.is_empty() { 0 } else { value(k) },
                cs,
                cs_gold: (cs * minion_gold(k.t)).round() as i64,
                towers,
                tower_gold: towers as i64 * TOWER_GOLD,
                allies: fallen.len(),
                allies_gold: fallen.iter().map(|o| value(o)).sum(),
                total: 0,
            };
            loss.total = loss.kill + loss.cs_gold + loss.tower_gold + loss.allies_gold;
            let shift = Shift {
                gold: loss.total as f64,
                kills: (1 + fallen.len()) as f64,
                lost: lost
                    .into_iter()
                    .chain(buildings.iter().copied())
                    .map(|o| (o.kind, o.t))
                    .collect(),
            };
            let at = (k.t + AFTER_DEATH).min(end).max(k.t);
            // Mortes (dos dois times) na mesma briga, antes desta.
            let earlier = g
                .kills
                .iter()
                .filter(|o| o.t < k.t && k.t - o.t <= FIGHT_TIME)
                .filter(|o| near(o, k.x, k.y, FIGHT_NEAR))
                .count();
            let killer = involved.first().and_then(|i| g.spot_before(*i, k.t));
            let gold = pocket(g, me, k.t);
            let tags = [
                (
                    DeathTag::Behind,
                    g.spot_before(me, k.t)
                        .zip(killer)
                        .is_some_and(|(m, x)| behind(&m, &x)),
                ),
                (
                    DeathTag::BeforeObjective,
                    before_objective(k.t, k.x, k.y, team, &g.objectives),
                ),
                (DeathTag::FirstInFight, first_in_fight(kind, earlier)),
                (
                    DeathTag::Overextended,
                    overextended(kind, allies, k.x, k.y, team),
                ),
                (DeathTag::Greedy, greedy(gold)),
            ]
            .into_iter()
            .filter_map(|(tag, yes)| yes.then_some(tag))
            .collect();
            Death {
                t: k.t,
                zone: zone(k.x, k.y, team),
                x: k.x,
                y: k.y,
                kind,
                level,
                caught: matches!(kind, DeathKind::Ganked | DeathKind::Caught),
                killers: involved.iter().map(|i| g.players[*i].champion).collect(),
                allies,
                lost: lost.map(|o| o.kind),
                chance: winprob::cost(g, team, at, &shift),
                loss,
                tags,
                gold,
            }
        })
        .collect();
    // `revenge` depende da morte anterior.
    for i in 1..list.len() {
        if revenge(&list[i - 1], &list[i]) {
            list[i].tags.push(DeathTag::Revenge);
            list[i].tags.sort_unstable();
        }
    }
    list
}

/// Ouro e chance de vitória de um CS abaixo (ou acima) de `target` ao longo da partida: o ouro das
/// tropas a mais ou a menos (efeito em você: negativo = faltou) e quanto ele mexia na chance no
/// minuto em que mais pesou. `target` `None` = nada a comparar naquele minuto.
fn farm_cost(g: &Game, me: usize, target: impl Fn(f64) -> Option<f64>) -> (f64, f64) {
    let team = g.players[me].team;
    let (mut gold, mut prev, mut worst) = (0.0, 0.0, 0.0_f64);
    for f in g.frames.iter().filter(|f| f.t > 0) {
        let short = target(f.t as f64 / 60_000.0).map_or(0.0, |x| x - f.spots[me].cs as f64);
        gold += (short - prev) * minion_gold(f.t);
        prev = short;
        let shift = Shift {
            gold,
            ..Default::default()
        };
        let c = winprob::cost(g, team, f.t, &shift);
        if c.abs() > worst.abs() {
            worst = c;
        }
    }
    (-gold, worst)
}

/// Soma do ouro e da chance das mortes que passam em `f`.
fn deaths_cost(deaths: &[Death], f: impl Fn(&Death) -> bool) -> (Option<f64>, Option<f64>) {
    let list: Vec<_> = deaths.iter().filter(|d| f(d)).collect();
    if list.is_empty() {
        return (None, None);
    }
    (
        Some(-list.iter().map(|d| d.loss.total as f64).sum::<f64>()),
        Some(list.iter().map(|d| d.chance).sum()),
    )
}

/// Ouro e chance de um ponto que vem de uma métrica (CS e mortes; o resto fica sem custo).
fn price(g: &Game, me: usize, deaths: &[Death], tip: &mut Tip) {
    match tip.id {
        "cs" => {
            // O total da comparação espalhado pela partida com a forma da curva da rota.
            let lane = g.players[me].lane.unwrap_or(2);
            let end = g.minutes();
            let total = tip.target * end;
            let (gold, chance) = farm_cost(g, me, |m| Some(versus::cs_along(total, lane, end, m)));
            (tip.gold, tip.chance) = (Some(gold), Some(chance));
        }
        "deaths" => (tip.gold, tip.chance) = deaths_cost(deaths, |_| true),
        _ => {}
    }
}

/// As maiores variações da chance de vitória, sem sobreposição, em ordem de tempo.
fn swings(g: &Game, me: usize) -> Vec<Swing> {
    const STEP: i64 = 10_000;
    let team = g.players[me].team;
    let end = g.frames.last().map_or(0, |f| f.t);
    let chance: Vec<f64> = (0..=end / STEP)
        .map(|i| winprob::at(g, team, i * STEP))
        .collect();
    let width = (SWING / STEP) as usize;
    let mut windows: Vec<(usize, f64)> = (0..chance.len().saturating_sub(width))
        .map(|i| (i, chance[i + width] - chance[i]))
        .filter(|(_, d)| d.abs() >= MIN_SWING)
        .collect();
    windows.sort_by(|a, b| b.1.abs().total_cmp(&a.1.abs()).then(a.0.cmp(&b.0)));
    let mut picked: Vec<usize> = Vec::new();
    for (i, _) in windows {
        if picked.len() < 4 && picked.iter().all(|p| p.abs_diff(i) >= width) {
            picked.push(i);
        }
    }
    picked.sort_unstable();
    picked
        .into_iter()
        .map(|i| {
            let (from, to) = (i as i64 * STEP, (i + width) as i64 * STEP);
            let inside = |t: i64| (from..=to).contains(&t);
            let fell = |mine: bool| {
                g.kills
                    .iter()
                    .filter(|k| inside(k.t) && ally(g, me, k.victim) == mine)
                    .count()
            };
            let got = |mine: bool| {
                g.objectives
                    .iter()
                    .filter(|o| inside(o.t) && (o.team == team) == mine)
                    .map(|o| o.kind)
                    .collect::<Vec<_>>()
            };
            Swing {
                from,
                to,
                before: chance[i],
                after: chance[i + width],
                kills: fell(false),
                deaths: fell(true),
                died: g.kills.iter().any(|k| inside(k.t) && k.victim == me),
                taken: got(true),
                lost: got(false),
            }
        })
        .collect()
}

/// Pontos que vêm da linha do tempo, com a direção (verdadeiro = a melhorar).
fn moments(g: &Game, me: usize, deaths: &[Death], points: &[Point]) -> Vec<(bool, Tip)> {
    let team = g.players[me].team;
    let mut out = Vec::new();
    let bad = |out: &mut Vec<(bool, Tip)>, tip: Tip| out.push((true, tip));
    let times = |f: &dyn Fn(&Death) -> bool| -> Vec<i64> {
        deaths.iter().filter(|d| f(d)).map(|d| d.t).collect()
    };
    let death_tip = |id, value: f64, target: f64, f: &dyn Fn(&Death) -> bool, weight: f64| {
        let (gold, chance) = deaths_cost(deaths, f);
        Tip {
            id,
            value,
            target,
            times: times(f),
            gold,
            chance,
            weight,
            ..Default::default()
        }
    };
    let lane = g.players[me].lane;
    let early = |d: &Death| d.t < EARLY;
    let n = times(&early).len();
    if early_deaths(n, lane) {
        bad(
            &mut out,
            death_tip("earlyDeaths", n as f64, 0.0, &early, 0.7),
        );
    }
    let lost = |d: &Death| d.lost.is_some();
    let n = times(&lost).len() as f64;
    if n > 0.0 {
        bad(
            &mut out,
            death_tip("objectiveDeaths", n, 0.0, &lost, 0.3 + 0.2 * n),
        );
    }
    let caught = |d: &Death| d.caught;
    let n = times(&caught).len();
    if caught_often(n) {
        let (n, total) = (n as f64, deaths.len() as f64);
        bad(
            &mut out,
            death_tip("caught", n, total, &caught, 0.2 + 0.15 * n),
        );
    }
    // A morte que mais custou, com o detalhe dela na janela (achada pelo tempo), se ela já não é o
    // único momento de outro ponto.
    let alone = |t: i64| !out.iter().any(|(_, x): &(bool, Tip)| x.times == [t]);
    if let Some(d) = deaths
        .iter()
        .filter(|d| d.chance <= -COSTLY)
        .min_by(|a, b| a.chance.total_cmp(&b.chance))
        .filter(|d| alone(d.t))
    {
        let one = |x: &Death| x.t == d.t;
        bad(
            &mut out,
            death_tip("costlyDeath", d.loss.total as f64, 0.0, &one, 0.5),
        );
    }
    // Vantagem jogada fora.
    let best = points
        .iter()
        .filter_map(|p| Some((p.t, p.win?)))
        .max_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((t, win)) = best.filter(|b| b.1 >= 0.75)
        && !g.players[me].win
    {
        bad(
            &mut out,
            Tip {
                id: "thrown",
                value: win,
                times: vec![t],
                weight: 0.5,
                ..Default::default()
            },
        );
    }
    // Farm que cai depois da fase de rotas (só quem vive de tropas): o custo é o das tropas que o
    // ritmo de antes teria dado.
    if matches!(lane, Some(0 | 2 | 3))
        && let (Some(a), Some(b)) = (g.frame_at(15), g.frames.last())
        && b.t >= 24 * 60_000
    {
        let before = a.spots[me].cs as f64 / 15.0;
        let after = (b.spots[me].cs - a.spots[me].cs) as f64 / ((b.t - a.t) as f64 / 60_000.0);
        if before >= 5.0 && after < before * 0.7 {
            let (base, at) = (a.spots[me].cs as f64, a.t as f64 / 60_000.0);
            let (gold, chance) = farm_cost(g, me, |m| (m > at).then_some(base + before * (m - at)));
            bad(
                &mut out,
                Tip {
                    id: "farmDrop",
                    value: after,
                    target: before,
                    gold: Some(gold),
                    chance: Some(chance),
                    weight: 0.45,
                    ..Default::default()
                },
            );
        }
    }
    if g.map == RIFT_MAP && lane != Some(4) && g.minutes() >= 20.0 {
        let mine = g.players[me].control_wards;
        let foe = g.opponent(me).map_or(0, |i| g.players[i].control_wards);
        if mine == 0 && foe >= 1 {
            bad(
                &mut out,
                Tip {
                    id: "controlWards",
                    target: foe as f64,
                    weight: 0.25,
                    ..Default::default()
                },
            );
        }
    }
    // Fase de rotas contra o oponente direto: o custo é o da diferença, se não existisse.
    if let Some(foe) = g.opponent(me) {
        let diff = |minute, f: fn(&crate::game::Spot) -> i64| {
            let s = &g.frame_at(minute)?.spots;
            Some(f(&s[me]) - f(&s[foe]))
        };
        let mut lane_tip = |id, d: Option<i64>, cut: i64, minute: i64, gold_each: f64| {
            if let Some(d) = d.filter(|d| lane_gap(*d as f64, cut)) {
                let gold = d as f64 * gold_each;
                let shift = Shift {
                    gold: -gold,
                    ..Default::default()
                };
                let tip = Tip {
                    id,
                    value: d as f64,
                    gold: Some(gold),
                    chance: Some(winprob::cost(g, team, minute * 60_000, &shift)),
                    weight: 0.35 + 0.15 * (d.abs() as f64 / cut as f64).min(3.0),
                    ..Default::default()
                };
                out.push((d < 0, tip));
            }
        };
        lane_tip("laneGold", diff(15, |s| s.gold), lane_gold(lane), 15, 1.0);
        if let Some(cut) = lane_cs(lane) {
            lane_tip("laneCs", diff(10, |s| s.cs), cut, 10, minion_gold(0));
        }
    }
    out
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
/// fatos (sem refeitas, as mais novas primeiro), pelas mesmas regras de `moments`. Só você contra
/// você mesmo; do mais frequente para o menos.
pub fn recurring(lines: &[Line]) -> Vec<Habit> {
    habits(lines)
}

/// `recurring` sobre linhas já escolhidas (o plano da seleção passa as de uma rota ou as 20
/// anteriores): das que contam (Rift, sem refeitas, com os fatos), as `HABIT_GAMES` primeiras.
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
        .filter(|l| !l.remake && l.map == RIFT_MAP)
        .filter_map(|l| {
            let facts = l.detail.as_ref()?.facts.as_ref()?;
            Some((LANES.iter().position(|x| *x == l.lane), facts))
        })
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

/// O que mostrar primeiro: o peso da métrica ou, se maior, o da chance de vitória que mexeu; no
/// máximo `MAX_DEATH_TIPS` pontos sobre as mortes; até `max`.
fn top(mut list: Vec<Tip>, max: usize) -> Vec<Tip> {
    let key = |t: &Tip| {
        t.chance
            .map_or(t.weight, |c| t.weight.max(c.abs() * CHANCE_WEIGHT))
    };
    list.sort_by(|a, b| key(b).total_cmp(&key(a)));
    let mut deaths = 0;
    list.retain(|t| {
        let death = DEATH_TIPS.contains(&t.id);
        deaths += usize::from(death);
        !death || deaths <= MAX_DEATH_TIPS
    });
    list.truncate(max);
    list
}

fn points(g: &Game, me: usize, reference: Option<&Reference>) -> Vec<Point> {
    let team = g.players[me].team;
    let side = if team == 100 { 1 } else { -1 };
    let foe = g.opponent(me);
    let end = g.minutes();
    let averages = reference.filter(|_| g.map == RIFT_MAP).map(|r| &r.averages);
    let reference_cs = |t: i64| {
        let a = averages?;
        let m = t as f64 / 60_000.0;
        match g.players[me].lane {
            Some(lane) => Some(versus::cs_along(a.expected(Stat::Cs, end)?, lane, end, m)),
            None => a.expected(Stat::Cs, m),
        }
    };
    g.frames
        .iter()
        .map(|f| Point {
            t: f.t,
            win: (g.map == RIFT_MAP).then(|| winprob::at(g, team, f.t)),
            team_gold: f
                .spots
                .iter()
                .zip(&g.players)
                .map(|(s, p)| s.gold * if p.team == 100 { side } else { -side })
                .sum(),
            lane_gold: foe.map(|i| f.spots[me].gold - f.spots[i].gold),
            reference_cs: reference_cs(f.t),
        })
        .collect()
}

fn side(g: &Game, team: i64) -> Side {
    let sum = |f: fn(&Player) -> i64| {
        g.players
            .iter()
            .filter(|p| p.team == team)
            .map(f)
            .sum::<i64>()
    };
    let n = |kinds: &[Objective]| {
        g.objectives
            .iter()
            .filter(|o| o.team == team && kinds.contains(&o.kind))
            .count()
    };
    Side {
        kills: sum(|p| p.kills),
        gold: sum(|p| p.gold),
        towers: n(&[Objective::Tower]),
        dragons: n(&[Objective::Dragon, Objective::Elder]),
        barons: n(&[Objective::Baron]),
        heralds: n(&[Objective::Herald]),
        grubs: n(&[Objective::Grubs]),
        bans: g.bans[usize::from(team != 100)].clone(),
    }
}

/// Os pontos a melhorar e os destaques, já na ordem de `top`.
fn pick(
    g: &Game,
    me: usize,
    metrics: &[Metric],
    deaths: &[Death],
    points: &[Point],
) -> (Vec<Tip>, Vec<Tip>) {
    let rift = g.map == RIFT_MAP;
    let (mut tips, mut highlights) = (Vec::new(), Vec::new());
    for m in metrics {
        // Ouro repete CS e abates; dano a objetivos e torres depende demais do campeão.
        if matches!(
            m.id,
            "gold" | "takedowns" | "objectives" | "turrets" | "damageShare"
        ) {
            continue;
        }
        let Some(mut t) = m.tip() else { continue };
        // As mortes só têm custo como ponto a melhorar.
        if rift && (m.verdict == Some(Verdict::Bad) || m.id == "cs") {
            price(g, me, deaths, &mut t);
        }
        match m.verdict {
            Some(Verdict::Bad) => tips.push(t),
            Some(Verdict::Good) => highlights.push(t),
            _ => {}
        }
    }
    if rift {
        for (worse, tip) in moments(g, me, deaths, points) {
            if worse { &mut tips } else { &mut highlights }.push(tip);
        }
    }
    (top(tips, MAX_TIPS), top(highlights, MAX_HIGHLIGHTS))
}

/// A regra do foco de uma partida sem a referência do elo nem a sua média (só o oponente e os
/// momentos): o que os fatos guardam (`progress::facts`), que não pedem nada ao lolalytics. A
/// análise aberta troca pela regra que ela mostrou (`career::review`).
pub(crate) fn plain_focus(g: &Game, me: usize, deaths: &[Death]) -> Option<Focus> {
    let metrics = metrics(g, me, None, None);
    let points = points(g, me, None);
    let (tips, _) = pick(g, me, &metrics, deaths, &points);
    focus(&tips, deaths)
}

pub fn review(
    g: &Game,
    me: usize,
    line: &Line,
    reference: Option<Reference>,
    usual: Option<&Usual>,
) -> Review {
    let p = &g.players[me];
    let rift = g.map == RIFT_MAP;
    let metrics = metrics(g, me, reference.as_ref(), usual);
    let points = points(g, me, reference.as_ref());
    let deaths = if rift { deaths(g, me) } else { Vec::new() };
    let (tips, highlights) = pick(g, me, &metrics, &deaths, &points);
    let series = |i: usize, f: fn(&Spot) -> i64| g.frames.iter().map(|x| f(&x.spots[i])).collect();
    let rows = g
        .players
        .iter()
        .enumerate()
        .map(|(i, x)| Row {
            champion: x.champion,
            lane: lane_name(x.lane),
            ally: x.team == p.team,
            me: i == me,
            level: x.level,
            kills: x.kills,
            deaths: x.deaths,
            assists: x.assists,
            cs: x.cs,
            gold: x.gold,
            damage: x.damage,
            vision: x.vision,
            items: x.items.to_vec(),
            spells: x.spells,
            keystone: x.keystone,
            sub_style: x.sub_style,
            kp: kill_share(g, x),
            taken: x.taken,
            mitigated: x.mitigated,
            heal: x.heal,
            physical: x.physical,
            magic: x.magic,
            true_damage: x.true_damage,
            spree: x.spree,
            multi: x.multi,
            cc: x.cc,
            wards: x.wards,
            wards_killed: x.wards_killed,
            control_wards: x.control_wards,
            gold_spent: x.gold_spent,
            objectives: x.objective_damage,
            turrets: x.turret_damage,
            series: Series {
                gold: series(i, |s| s.gold),
                cs: series(i, |s| s.cs),
                level: series(i, |s| s.level),
            },
        })
        .collect();
    Review {
        id: g.id,
        queue: g.queue,
        rift,
        created: g.created,
        duration: g.duration,
        patch: g.patch.clone(),
        win: p.win,
        blue: p.team == 100,
        champion: p.champion,
        lane: lane_name(p.lane),
        opponent: g.opponent(me).map_or(0, |i| g.players[i].champion),
        lp: line.lp.clone(),
        usual_games: usual.map_or(0, |u| u.games),
        swings: if rift { swings(g, me) } else { Vec::new() },
        marks: g
            .objectives
            .iter()
            .filter(|o| o.kind != Objective::Tower)
            .map(|o| Mark {
                t: o.t,
                kind: o.kind,
                ally: o.team == p.team,
            })
            .collect(),
        kills: g
            .kills
            .iter()
            .filter(|k| k.killer == Some(me) || k.assists.contains(&me))
            .map(|k| k.t)
            .collect(),
        focus: focus(&tips, &deaths),
        lost_phase: if rift {
            lost_phase(&points, p.win)
        } else {
            None
        },
        missed: if rift { missed(g, me) } else { Vec::new() },
        replay: if rift { replay(g, me) } else { Vec::new() },
        close: rift && close(&points),
        rule: None,
        tips,
        highlights,
        mine: side(g, p.team),
        theirs: side(g, 300 - p.team),
        recurring: Vec::new(),
        reference,
        metrics,
        points,
        deaths,
        rows,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::tests::{details, kill, monster, timeline};
    use crate::lola::averages::Averages;
    use serde_json::json;

    fn reference() -> Reference {
        Reference {
            tier: "platinum".into(),
            averages: Averages {
                n: 5000,
                minutes: 30.0,
                kills: 5.0,
                deaths: 5.0,
                assists: 6.0,
                gold: 12000.0,
                cs: 240.0,
                damage: 12000.0,
                taken: 30000.0,
            },
            page_url: String::new(),
        }
    }

    fn run(events: Vec<serde_json::Value>) -> Review {
        let g = Game::parse(&details(), Some(&timeline(events))).unwrap();
        let line = Line::from_game(&g, 1);
        review(&g, 1, &line, Some(reference()), None)
    }

    fn metric<'a>(r: &'a Review, id: &str) -> &'a Metric {
        r.metrics.iter().find(|m| m.id == id).unwrap()
    }

    fn ids(list: &[Tip]) -> Vec<&str> {
        list.iter().map(|t| t.id).collect()
    }

    #[test]
    fn compares_with_the_reference() {
        let r = run(Vec::new());
        // 180 de CS em 30 min = 6/min contra 8/min; 18 mil de dano contra 12 mil.
        let cs = metric(&r, "cs");
        assert_eq!((cs.mine, cs.reference), (6.0, Some(8.0)));
        assert_eq!(cs.verdict, Some(Verdict::Bad));
        assert_eq!(metric(&r, "damage").verdict, Some(Verdict::Good));
        assert_eq!(metric(&r, "gold").verdict, Some(Verdict::Even));
        // 3 mortes contra 5: passa de uma e meia.
        let deaths = metric(&r, "deaths");
        assert_eq!(
            (deaths.verdict, deaths.lower_better),
            (Some(Verdict::Good), true)
        );
        assert_eq!(metric(&r, "kp").opponent, Some(0.5));
        assert_eq!(ids(&r.tips), ["cs"]);
        assert!(ids(&r.highlights).contains(&"damage"));
        assert_eq!(r.tips[0].against, "reference");
        // O foco é o primeiro ponto; não é sobre mortes, a regra é a dele.
        let focus = r.focus.as_ref().unwrap();
        assert_eq!((focus.tip, focus.rule), ("cs", "cs"));
        assert_eq!((r.champion, r.opponent, r.lane), (102, 107, "jungle"));
        assert_eq!(r.rows.iter().filter(|x| x.me).count(), 1);
        assert_eq!(r.mine.kills, 20);
        assert_eq!((&r.mine.bans, &r.theirs.bans), (&vec![238], &vec![157]));
        // Cada quadro vira um valor da série de cada um, na ordem dos pontos do gráfico.
        let me = r.rows.iter().find(|x| x.me).unwrap();
        assert_eq!((me.kp, me.series.gold.len()), (0.5, r.points.len()));
        assert_eq!((me.series.gold[10], me.series.cs[10]), (4700, 60));
        assert_eq!(me.series.level[10], 6);
    }

    #[test]
    fn one_death_more_is_noise() {
        let m = Metric {
            usual: Some(3.0),
            ..Metric::new("deaths", 4.0)
        };
        assert_eq!(m.clone().judge().verdict, Some(Verdict::Even));
        let m = Metric { mine: 5.0, ..m };
        assert_eq!(m.judge().verdict, Some(Verdict::Bad));
        assert_eq!(Metric::new("kp", 0.5).judge().verdict, None);
    }

    #[test]
    fn deaths_tell_the_story() {
        let r = run(vec![
            kill(300_000, 7, 2, &[8]),
            kill(500_000, 7, 2, &[6, 8]),
            monster(540_000, 7, "DRAGON"),
            kill(700_000, 9, 2, &[]),
        ]);
        assert_eq!(r.deaths.len(), 3);
        assert_eq!(r.deaths[0].killers, vec![107, 108]);
        assert_eq!(r.deaths[0].zone, Zone::AllyJungle);
        // O aliado 3 está perto (pelas posições), mas ninguém mais morreu em volta: foi emboscada.
        assert!(r.deaths[0].allies >= 1);
        let kinds: Vec<_> = r.deaths.iter().map(|d| d.kind).collect();
        assert_eq!(
            kinds,
            [DeathKind::Ganked, DeathKind::Ganked, DeathKind::Solo]
        );
        assert!(r.deaths[0].caught && !r.deaths[2].caught);
        assert_eq!(r.deaths[1].lost, Some(Objective::Dragon));
        assert_eq!(r.deaths[2].lost, None);
        // Primeiro abate da partida, com assistência, até o nível 6: 300 + 100 + 150.
        assert_eq!(r.deaths[0].loss.kill, 550);
        assert!(r.deaths[2].loss.kill >= 300);
        for d in &r.deaths {
            let l = &d.loss;
            assert_eq!(l.total, l.kill + l.cs_gold + l.tower_gold + l.allies_gold);
            assert!(d.chance < 0.0, "{d:?}");
        }
        // O dragão entregue pesa na chance.
        assert!(r.deaths[1].chance < r.deaths[2].chance);
        let tips = ids(&r.tips);
        assert!(tips.contains(&"earlyDeaths") && tips.contains(&"objectiveDeaths"));
        assert!(tips.iter().filter(|t| DEATH_TIPS.contains(t)).count() <= MAX_DEATH_TIPS);
        let early = r.tips.iter().find(|t| t.id == "earlyDeaths").unwrap();
        assert_eq!(early.times, vec![300_000, 500_000, 700_000]);
        let total: i64 = r.deaths.iter().map(|d| d.loss.total).sum();
        assert_eq!(early.gold, Some(-total as f64));
        assert!(early.chance.unwrap() < 0.0);
    }

    #[test]
    fn kill_value_and_death_timer() {
        assert_eq!(bounty(3, false, false), 300);
        assert_eq!(bounty(9, false, true), 495);
        assert_eq!(bounty(18, true, false), 520);
        assert_eq!(death_timer(1, 60_000), 10.0);
        // Aos 20 min, 10 meios minutos depois dos 15: +4,25%.
        assert!((death_timer(10, 20 * 60_000) - 32.5 * 1.0425).abs() < 1e-9);
        // Com o acréscimo travado em 50%.
        assert_eq!(death_timer(18, 90 * 60_000), 52.5 * 1.5);
    }

    #[test]
    fn missing_farm_costs_gold_and_chance() {
        let g = Game::parse(&details(), Some(&timeline(Vec::new()))).unwrap();
        // 10 CS acima do que se fez em cada minuto: falta ouro e a chance cai.
        let (gold, chance) = farm_cost(&g, 1, |m| {
            Some(g.spot_before(1, (m * 60_000.0) as i64).unwrap().cs as f64 + 10.0)
        });
        assert!((gold + 10.0 * minion_gold(0)).abs() < 1e-9, "{gold}");
        assert!(chance < 0.0);
        // Acima da comparação: o contrário.
        let (gold, chance) = farm_cost(&g, 1, |_| Some(0.0));
        assert!(gold > 0.0 && chance > 0.0);
    }

    #[test]
    fn cost_ranks_tips_and_death_tips_are_capped() {
        let tip = |id, weight, chance: Option<f64>| Tip {
            id,
            weight,
            chance,
            ..Default::default()
        };
        let list = vec![
            tip("vision", 0.4, None),
            tip("deaths", 0.3, Some(-0.2)),
            tip("caught", 0.3, Some(-0.01)),
            tip("earlyDeaths", 0.7, Some(-0.05)),
            tip("objectiveDeaths", 0.5, Some(-0.08)),
            tip("costlyDeath", 0.5, Some(-0.1)),
        ];
        assert_eq!(
            ids(&top(list, 5)),
            ["deaths", "costlyDeath", "earlyDeaths", "vision"]
        );
    }

    #[test]
    fn caught_alone_far_from_allies() {
        let far = |t| {
            let mut k = kill(t, 7, 2, &[8]);
            k["position"] = json!({"x": 12000, "y": 12000});
            k
        };
        let r = run(vec![far(1_000_000), far(1_200_000)]);
        assert!(r.deaths.iter().all(|d| d.caught && d.allies == 0));
        assert!(ids(&r.tips).contains(&"caught"));
    }

    #[test]
    fn swings_do_not_overlap() {
        let soul: Vec<_> = (0..4)
            .map(|i| monster(600_000 + i * 1000, 7, "DRAGON"))
            .collect();
        let r = run(soul);
        assert!(!r.swings.is_empty());
        let s = &r.swings[0];
        assert!(s.after < s.before && s.lost.contains(&Objective::Dragon));
        assert!(r.swings.windows(2).all(|w| w[0].to <= w[1].from));
        assert_eq!(r.points.len(), 31);
        assert_eq!(r.points[15].lane_gold, Some(300));
        assert_eq!(r.marks.len(), 4);
    }

    #[test]
    fn thrown_lead_only_in_a_loss() {
        let souls: Vec<_> = (0..4)
            .map(|i| monster(400_000 + i, 2, "DRAGON"))
            .chain([monster(1_200_000, 2, "BARON_NASHOR")])
            .collect();
        assert!(!ids(&run(souls.clone()).tips).contains(&"thrown"));
        let mut lost = details();
        for p in lost["participants"].as_array_mut().unwrap() {
            let blue = p["teamId"] == 100;
            p["stats"]["win"] = json!(!blue);
        }
        let g = Game::parse(&lost, Some(&timeline(souls))).unwrap();
        let r = review(&g, 1, &Line::from_game(&g, 1), None, None);
        assert!(ids(&r.tips).contains(&"thrown"), "{:?}", r.tips);
    }

    #[test]
    fn average_cs_follows_the_lane_curve() {
        use crate::live::{Player as Live, Team};
        let reference = reference();
        // O CS que a comparação ao vivo dá à média no minuto `m` (antes dos 5, a reta desde o zero).
        let live = |position: &str, m: f64| {
            let me = Live {
                alias: "Chogath".into(),
                team: Team::Order,
                position: position.into(),
                items: Vec::new(),
                cs: 0,
                kills: 0,
                deaths: 0,
                assists: 0,
                ward_score: 0.0,
                dead: false,
                spells: Default::default(),
                hidden: false,
                level: 1,
            };
            let at = |m: f64| {
                let v = versus::view(&me, m * 60.0, &reference).unwrap();
                v.lines.iter().find(|l| l.id == "cs").unwrap().reference
            };
            if m < versus::START {
                at(versus::START) * m / versus::START
            } else {
                at(m)
            }
        };
        let positions = ["TOP", "JUNGLE", "MIDDLE", "BOTTOM", "UTILITY"];
        for (lane, position) in positions.into_iter().enumerate() {
            let mut g = Game::parse(&details(), Some(&timeline(Vec::new()))).unwrap();
            g.players[1].lane = Some(lane);
            for f in &mut g.frames {
                f.spots[1].cs = live(position, f.t as f64 / 60_000.0).round() as i64;
            }
            let r = review(
                &g,
                1,
                &Line::from_game(&g, 1),
                Some(reference.clone()),
                None,
            );
            let at = |i: usize| {
                (
                    g.frames[i].spots[1].cs as f64,
                    r.points[i].reference_cs.unwrap(),
                )
            };
            // Quem está na média não fica "atrás" nem "à frente" (a tela pede 8 de CS)...
            for i in 0..r.points.len() {
                let (mine, avg) = at(i);
                assert!(
                    (mine - avg).abs() < 8.0,
                    "{position} aos {i} min: {mine} contra {avg:.1}"
                );
            }
            // ... nem acima ou abaixo em fase nenhuma (rotas até 14, meio até 25, fim; corte de 12%).
            for (a, b) in [(0, 14), (14, 25), (25, 30)] {
                let (mine, avg) = (at(b).0 - at(a).0, at(b).1 - at(a).1);
                assert!(
                    (mine / avg - 1.0).abs() < 0.12,
                    "{position} de {a} a {b}: {mine} contra {avg:.1}"
                );
            }
            // A regra por duração (partidas inteiras) dava de 9 a 11 de CS a mais aos 5 min.
            if matches!(position, "TOP" | "BOTTOM") {
                let whole = reference.averages.expected(Stat::Cs, 5.0).unwrap();
                assert!(
                    whole - at(5).0 >= 8.0,
                    "{position}: {whole:.1} contra {}",
                    at(5).0
                );
            }
        }
        // Sem rota, fica a regra por duração (a de antes).
        let mut g = Game::parse(&details(), Some(&timeline(Vec::new()))).unwrap();
        g.players[1].lane = None;
        let r = review(
            &g,
            1,
            &Line::from_game(&g, 1),
            Some(reference.clone()),
            None,
        );
        assert_eq!(
            r.points[10].reference_cs,
            reference.averages.expected(Stat::Cs, 10.0)
        );
    }

    #[test]
    fn aram_has_no_lanes_nor_win_chance() {
        let mut d = details();
        d["mapId"] = json!(12);
        d["queueId"] = json!(450);
        let g = Game::parse(&d, Some(&timeline(vec![kill(300_000, 7, 2, &[])]))).unwrap();
        let r = review(&g, 1, &Line::from_game(&g, 1), None, None);
        assert!(!r.rift && r.deaths.is_empty() && r.swings.is_empty());
        assert!(r.points.iter().all(|p| p.win.is_none()));
        let with = review(&g, 1, &Line::from_game(&g, 1), Some(reference()), None);
        assert!(with.points.iter().all(|p| p.reference_cs.is_none()));
        assert!(r.metrics.iter().all(|m| m.id != "cs" && m.id != "vision"));
        assert!(r.tips.is_empty());
    }

    fn habit_line(id: i64, lane: &str, facts: Facts) -> Line {
        Line {
            id,
            created: 1000 - id,
            map: RIFT_MAP,
            lane: lane.into(),
            detail: Some(crate::profile::Detail {
                facts: Some(facts),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    fn early(deaths15: i64) -> Facts {
        Facts {
            deaths15,
            ..Default::default()
        }
    }

    fn habit_ids(h: &[Habit]) -> Vec<(&str, usize, usize)> {
        h.iter().map(|h| (h.id, h.games, h.total)).collect()
    }

    #[test]
    fn habits_use_the_same_rule_as_the_game() {
        let events = vec![
            kill(300_000, 7, 2, &[8]),
            kill(500_000, 7, 2, &[6, 8]),
            monster(540_000, 7, "DRAGON"),
            kill(700_000, 9, 2, &[]),
        ];
        let g = Game::parse(&details(), Some(&timeline(events))).unwrap();
        let ds = deaths(&g, 1);
        let fired: Vec<&str> = moments(&g, 1, &ds, &points(&g, 1, None))
            .into_iter()
            .filter(|(worse, _)| *worse)
            .map(|(_, t)| t.id)
            .collect();
        // A mesma partida três vezes (ids diferentes): o que ela tem vira hábito, e só isso.
        let lines: Vec<Line> = (1..=3)
            .map(|id| Line {
                id,
                ..Line::from_game(&g, 1)
            })
            .collect();
        let habits = recurring(&lines);
        assert!(habits.iter().any(|h| h.id == "earlyDeaths"), "{habits:?}");
        for h in &habits {
            assert!(fired.contains(&h.id), "{} não é ponto na partida", h.id);
            assert_eq!((h.games, h.total), (3, 3));
        }
        for id in ["earlyDeaths", "caught", "laneGold", "laneCs"] {
            if fired.contains(&id) {
                assert!(habits.iter().any(|h| h.id == id), "{id} ficou de fora");
            }
        }
    }

    #[test]
    fn habit_needs_three_games_and_a_third() {
        // Duas em duas: pouco.
        let two: Vec<Line> = (1..=2).map(|i| habit_line(i, "middle", early(4))).collect();
        assert!(recurring(&two).is_empty());
        // 3 de 9: um terço, vale.
        let mut nine: Vec<Line> = (1..=3).map(|i| habit_line(i, "middle", early(5))).collect();
        nine.extend((4..=9).map(|i| habit_line(i, "middle", early(1))));
        assert_eq!(habit_ids(&recurring(&nine)), [("earlyDeaths", 3, 9)]);
        // 3 de 10: menos de um terço.
        nine.push(habit_line(10, "middle", early(0)));
        assert!(recurring(&nine).is_empty());
    }

    #[test]
    fn habits_keep_the_role_exceptions() {
        // Três mortes cedo: ponto só para o caçador.
        let jungle: Vec<Line> = (1..=3).map(|i| habit_line(i, "jungle", early(3))).collect();
        assert_eq!(habit_ids(&recurring(&jungle)), [("earlyDeaths", 3, 3)]);
        let mid: Vec<Line> = (1..=3).map(|i| habit_line(i, "middle", early(3))).collect();
        assert!(recurring(&mid).is_empty());
        // CS atrás aos 10 não conta para o suporte (nem entra no total); o ouro conta.
        let behind = Facts {
            cs_diff10: Some(-30.0),
            gold_diff15: Some(-1800.0),
            ..Default::default()
        };
        let mut list: Vec<Line> = (1..=3)
            .map(|i| habit_line(i, "support", behind.clone()))
            .collect();
        assert_eq!(habit_ids(&recurring(&list)), [("laneGold", 3, 3)]);
        list.extend((4..=6).map(|i| habit_line(i, "bottom", behind.clone())));
        let h = recurring(&list);
        assert!(h.contains(&Habit {
            id: "laneCs",
            games: 3,
            total: 3
        }));
        assert!(h.contains(&Habit {
            id: "laneGold",
            games: 6,
            total: 6
        }));
        // Na frente do oponente não é ponto a melhorar.
        let ahead = Facts {
            gold_diff15: Some(2000.0),
            ..Default::default()
        };
        let list: Vec<Line> = (1..=3)
            .map(|i| habit_line(i, "top", ahead.clone()))
            .collect();
        assert!(recurring(&list).is_empty());
    }

    /// Os pontos da fase de rotas de uma partida com você na rota `lane`, `gold` de ouro aos 15 e
    /// `cs` de CS aos 10 contra o oponente (o mesmo do outro time).
    fn lane_points(lane: usize, gold: i64, cs: i64) -> Vec<&'static str> {
        let mut g = Game::parse(&details(), Some(&timeline(Vec::new()))).unwrap();
        let foe = g.opponent(1).unwrap();
        g.players[1].lane = Some(lane);
        g.players[foe].lane = Some(lane);
        for f in &mut g.frames {
            f.spots[1].gold = f.spots[foe].gold;
            f.spots[1].cs = f.spots[foe].cs;
        }
        g.frames[15].spots[1].gold += gold;
        g.frames[10].spots[1].cs += cs;
        let ds = deaths(&g, 1);
        moments(&g, 1, &ds, &points(&g, 1, None))
            .into_iter()
            .map(|(_, t)| t.id)
            .filter(|id| matches!(*id, "laneGold" | "laneCs"))
            .collect()
    }

    #[test]
    fn lane_cuts_follow_the_role() {
        // Ouro aos 15: 900 atrás já é ponto para o suporte, não para o atirador.
        assert_eq!(lane_points(4, -900, 0), ["laneGold"]);
        assert!(lane_points(3, -900, 0).is_empty());
        assert_eq!(lane_points(3, -1700, 0), ["laneGold"]);
        // CS aos 10: 20 atrás é ponto no meio, não no topo nem para o caçador (cortes próprios).
        assert_eq!(lane_points(2, 0, -20), ["laneCs"]);
        assert!(lane_points(0, 0, -20).is_empty());
        assert!(lane_points(1, 0, -20).is_empty());
        assert_eq!(lane_points(1, 0, -21), ["laneCs"]);
        // O suporte não tem corte de CS.
        assert!(lane_points(4, 0, -40).is_empty());
        // Mortes cedo e cortes sem rota: os do meio.
        assert!(early_deaths(3, Some(1)) && !early_deaths(3, Some(2)) && !early_deaths(3, None));
        assert_eq!(lane_gold(None), LANE_GOLD[MIDDLE]);
        assert_eq!(lane_cs(None), LANE_CS[MIDDLE]);
    }

    #[test]
    fn habits_only_from_recent_rift_games_with_facts() {
        let mut list: Vec<Line> = (1..=3).map(|i| habit_line(i, "top", early(6))).collect();
        // Refeita, ARAM e partida sem os fatos não contam.
        list[0].remake = true;
        list[1].map = 12;
        list.push(Line {
            id: 50,
            map: RIFT_MAP,
            lane: "top".into(),
            ..Default::default()
        });
        assert!(recurring(&list).is_empty());
        // Só as 20 mais novas: as mortes cedo da 21ª em diante não entram.
        let mut list: Vec<Line> = (1..=20).map(|i| habit_line(i, "top", early(0))).collect();
        list.extend((21..=25).map(|i| habit_line(i, "top", early(6))));
        assert!(recurring(&list).is_empty());
        // Do mais frequente para o menos.
        let both = Facts {
            deaths15: 5,
            caught: 2,
            ..Default::default()
        };
        let mut list: Vec<Line> = (1..=3)
            .map(|i| habit_line(i, "top", both.clone()))
            .collect();
        list.push(habit_line(4, "top", early(5)));
        assert_eq!(
            habit_ids(&recurring(&list)),
            [("earlyDeaths", 4, 4), ("caught", 3, 4)]
        );
    }

    // ----- Causas de cada morte e foco -----

    fn dead(t: i64, x: f64, y: f64, level: i64, killers: &[i64], tags: &[DeathTag]) -> Death {
        Death {
            t,
            zone: zone(x, y, 100),
            x,
            y,
            kind: DeathKind::Solo,
            level,
            killers: killers.to_vec(),
            allies: 0,
            caught: false,
            lost: None,
            loss: Loss::default(),
            chance: -0.01,
            tags: tags.to_vec(),
            gold: None,
        }
    }

    #[test]
    fn behind_is_two_levels_or_an_item_of_gold() {
        let me = Spot {
            level: 6,
            gold: 5000,
            ..Default::default()
        };
        let foe = |level, gold| Spot {
            level,
            gold,
            ..Default::default()
        };
        assert!(behind(&me, &foe(8, 5000)));
        assert!(!behind(&me, &foe(7, 6499)));
        assert!(behind(&me, &foe(6, 6500)));
        assert!(!behind(&me, &foe(4, 3000)));
    }

    #[test]
    fn before_objective_looks_ninety_seconds_ahead() {
        let taken = |t, kind, team| crate::game::Taken {
            t,
            kind,
            team,
            x: 0.0,
            y: 0.0,
        };
        let t = 600_000;
        assert!(before_objective(
            t,
            0.0,
            0.0,
            100,
            &[taken(t + 90_000, Objective::Baron, 200)]
        ));
        assert!(!before_objective(
            t,
            0.0,
            0.0,
            100,
            &[taken(t + 90_001, Objective::Dragon, 200)]
        ));
        // Na briga do objetivo (perto e logo antes) é o `lost`, não esta; longe dele, conta.
        let at = |t, x, y| crate::game::Taken {
            t,
            kind: Objective::Dragon,
            team: 200,
            x,
            y,
        };
        assert!(!before_objective(
            t,
            9800.0,
            4400.0,
            100,
            &[at(t + 10_000, 9866.0, 4414.0)]
        ));
        assert!(before_objective(
            t,
            9800.0,
            4400.0,
            100,
            &[at(t + 30_000, 9866.0, 4414.0)]
        ));
        assert!(before_objective(
            t,
            2000.0,
            12_000.0,
            100,
            &[at(t + 10_000, 9866.0, 4414.0)]
        ));
        // O seu time pegou, era uma torre ou foi antes da morte: não.
        assert!(!before_objective(
            t,
            0.0,
            0.0,
            100,
            &[
                taken(t + 10_000, Objective::Dragon, 100),
                taken(t + 10_000, Objective::Tower, 200),
                taken(t - 1, Objective::Herald, 200),
            ]
        ));
    }

    #[test]
    fn revenge_is_soon_after_respawning_same_place_or_same_foe() {
        // Nível 1 aos 10 min: 10 s morto, renasce aos 610 s.
        let prev = dead(600_000, 5000.0, 5000.0, 1, &[107], &[]);
        let at = |t, x, killers: &[i64]| dead(t, x, 5000.0, 3, killers, &[]);
        assert!(revenge(&prev, &at(669_999, 5000.0, &[103])));
        assert!(!revenge(&prev, &at(670_000, 5000.0, &[103])));
        // Numa luta de time, não.
        let mut fight = at(650_000, 5000.0, &[103]);
        fight.kind = DeathKind::Teamfight;
        assert!(!revenge(&prev, &fight));
        // Longe, mas para o mesmo campeão; longe e outro campeão, não.
        assert!(revenge(&prev, &at(650_000, 12_000.0, &[108, 107])));
        assert!(!revenge(&prev, &at(650_000, 12_000.0, &[108])));
        // A até 3.000 u conta como o mesmo lugar.
        assert!(revenge(&prev, &at(650_000, 8000.0, &[])));
        assert!(!revenge(&prev, &at(650_000, 8001.0, &[])));
    }

    #[test]
    fn first_in_fight_only_in_fights() {
        assert!(first_in_fight(DeathKind::Skirmish, 0));
        assert!(first_in_fight(DeathKind::Teamfight, 0));
        assert!(!first_in_fight(DeathKind::Teamfight, 1));
        assert!(!first_in_fight(DeathKind::Solo, 0));
        assert!(!first_in_fight(DeathKind::Caught, 0));
    }

    #[test]
    fn overextended_is_alone_on_the_enemy_side() {
        // Azul na selva do vermelho e na rota de cima perto da torre inimiga: longe demais.
        assert!(overextended(DeathKind::Solo, 0, 10_000.0, 9000.0, 100));
        assert!(overextended(DeathKind::Caught, 0, 4300.0, 13_900.0, 100));
        // Com um aliado perto, por torre/tropa, ou na própria metade: não.
        assert!(!overextended(DeathKind::Solo, 1, 10_000.0, 9000.0, 100));
        assert!(!overextended(DeathKind::Executed, 0, 10_000.0, 9000.0, 100));
        assert!(!overextended(DeathKind::Solo, 0, 3821.0, 8101.0, 100));
        assert!(!overextended(DeathKind::Solo, 0, 7400.0, 7400.0, 100));
        // O vermelho, espelhado: a selva do azul é o lado inimigo; a dele, não.
        assert!(overextended(DeathKind::Solo, 0, 3821.0, 8101.0, 200));
        assert!(overextended(DeathKind::Solo, 0, 10_500.0, 1000.0, 200));
        assert!(!overextended(DeathKind::Solo, 0, 10_000.0, 9000.0, 200));
    }

    #[test]
    fn greedy_needs_the_gold_in_the_pocket() {
        assert!(!greedy(None));
        assert!(!greedy(Some(1299)));
        assert!(greedy(Some(1300)));
        let mut g = Game::parse(&details(), Some(&timeline(Vec::new()))).unwrap();
        g.frames[5].spots[1].current_gold = Some(1400);
        assert_eq!(pocket(&g, 1, 300_000), Some(1400));
        assert_eq!(pocket(&g, 1, 359_999), Some(1400));
        // O quadro seguinte (sem o dado) já vale.
        assert_eq!(pocket(&g, 1, 360_000), None);
        // Quadro de mais de 60 s antes não vale (o fim da partida, sem quadro depois).
        g.frames.truncate(6);
        assert_eq!(pocket(&g, 1, 360_001), None);
    }

    #[test]
    fn each_death_gets_its_causes() {
        let at = |mut k: serde_json::Value, x: i64, y: i64| {
            k["position"] = json!({"x": x, "y": y});
            k
        };
        let events = vec![
            // Para quem estava 2 níveis acima, com 1.400 no bolso.
            kill(300_000, 7, 2, &[]),
            // De novo no mesmo lugar, logo depois de renascer.
            kill(365_000, 7, 2, &[]),
            // A primeira de uma escaramuça, e o dragão vai 80 s depois (o `lost` só olha 60 s).
            kill(1_000_000, 7, 2, &[]),
            kill(1_005_000, 3, 8, &[]),
            monster(1_080_000, 7, "DRAGON"),
            // Um aliado morreu antes na mesma briga: não é a primeira.
            kill(1_500_000, 8, 3, &[]),
            kill(1_505_000, 8, 2, &[]),
            // Sozinho na selva inimiga.
            at(kill(1_700_000, 9, 2, &[]), 10_000, 9000),
        ];
        let mut g = Game::parse(&details(), Some(&timeline(events))).unwrap();
        g.frames[5].spots[6].level += 2;
        g.frames[5].spots[1].current_gold = Some(1400);
        g.frames[16].spots[1].current_gold = Some(900);
        let ds = deaths(&g, 1);
        let tags: Vec<&[DeathTag]> = ds.iter().map(|d| d.tags.as_slice()).collect();
        use DeathTag::*;
        assert_eq!(
            tags,
            [
                &[Behind, Greedy][..],
                &[Revenge],
                &[BeforeObjective, FirstInFight],
                &[],
                &[Overextended],
            ]
        );
        assert_eq!(ds[2].lost, None);
        let gold: Vec<_> = ds.iter().map(|d| d.gold).collect();
        assert_eq!(gold, [Some(1400), None, Some(900), None, None]);
    }

    fn death_tip(id: &'static str, times: &[i64]) -> Tip {
        Tip {
            id,
            times: times.to_vec(),
            ..Default::default()
        }
    }

    #[test]
    fn focus_is_the_first_tip_or_the_cause_that_repeats() {
        use DeathTag::*;
        let ds = [
            dead(100_000, 0.0, 0.0, 1, &[], &[Greedy]),
            dead(200_000, 0.0, 0.0, 1, &[], &[Greedy, Revenge]),
            dead(300_000, 0.0, 0.0, 1, &[], &[Revenge]),
            dead(900_000, 0.0, 0.0, 1, &[], &[Revenge]),
        ];
        assert_eq!(focus(&[], &ds), None);
        // Ponto que não é sobre mortes: a regra é a dele.
        let f = focus(&[death_tip("cs", &[]), death_tip("earlyDeaths", &[])], &ds).unwrap();
        assert_eq!((f.tip, f.rule), ("cs", "cs"));
        // Mortes cedo (as 3 primeiras): a ganância aparece em 2 delas e empata com a vingança, que
        // vem antes na ordem; a regra é a da causa e os momentos, os do ponto.
        let f = focus(
            &[death_tip("earlyDeaths", &[100_000, 200_000, 300_000])],
            &ds,
        )
        .unwrap();
        assert_eq!((f.tip, f.rule), ("earlyDeaths", "revenge"));
        assert_eq!(f.times, [100_000, 200_000, 300_000]);
        let f = focus(&[death_tip("caught", &[100_000, 200_000])], &ds).unwrap();
        assert_eq!(f.rule, "greedy");
        // Uma morte só: nenhuma causa se repete.
        let f = focus(&[death_tip("costlyDeath", &[300_000])], &ds).unwrap();
        assert_eq!(f.rule, "costlyDeath");
        // A métrica de mortes olha todas: 3 vinganças.
        let f = focus(&[death_tip("deaths", &[])], &ds).unwrap();
        assert_eq!((f.tip, f.rule), ("deaths", "revenge"));
        assert_eq!(f.times, [100_000, 200_000, 300_000, 900_000]);
        // Sem causas nas mortes: a regra do ponto.
        let plain: Vec<Death> = ds
            .iter()
            .map(|d| Death {
                tags: vec![],
                ..d.clone()
            })
            .collect();
        let f = focus(&[death_tip("deaths", &[])], &plain).unwrap();
        assert_eq!(f.rule, "deaths");
    }

    #[test]
    fn causes_and_focus_reach_the_window_with_the_contract_names() {
        let r = run(vec![
            kill(300_000, 7, 2, &[8]),
            kill(500_000, 7, 2, &[6, 8]),
            monster(540_000, 7, "DRAGON"),
            kill(700_000, 9, 2, &[]),
        ]);
        let v = serde_json::to_value(&r).unwrap();
        let focus = &v["focus"];
        assert_eq!(focus["tip"], json!(r.tips[0].id));
        assert!(focus["rule"].is_string() && focus["times"].is_array());
        let d = &v["deaths"][1];
        assert_eq!(d["tags"], json!(["beforeObjective"]));
        assert!(d["gold"].is_null());
        // Os nomes do serde são os mesmos de `DeathTag::id` (os da janela).
        for t in DeathTag::ALL {
            assert_eq!(serde_json::to_value(t).unwrap(), json!(t.id()));
        }
        // Sem pontos a melhorar: `null`.
        let calm = review(
            &Game::parse(&details(), Some(&timeline(Vec::new()))).unwrap(),
            1,
            &Line::default(),
            None,
            None,
        );
        assert!(calm.tips.is_empty(), "{:?}", calm.tips);
        assert!(serde_json::to_value(&calm).unwrap()["focus"].is_null());
    }

    // ----- Fase da derrota, o que aconteceu sem você e o roteiro de revisão -----

    fn pt(minute: f64, team_gold: i64, win: f64) -> Point {
        Point {
            t: (minute * 60_000.0) as i64,
            win: Some(win),
            team_gold,
            lane_gold: None,
            reference_cs: None,
        }
    }

    fn phase(points: &[Point]) -> Option<(GamePhase, i64)> {
        lost_phase(points, false).map(|l| (l.phase, l.gold))
    }

    #[test]
    fn lost_phase_is_where_the_team_gold_fell_most() {
        use GamePhase::*;
        // Rotas +500, meio −2.000, fim +500: o meio.
        let game = [
            pt(0.0, 0, 0.5),
            pt(7.0, 300, 0.5),
            pt(14.0, 500, 0.55),
            pt(25.0, -1500, 0.3),
            pt(30.5, -1000, 0.2),
        ];
        assert_eq!(phase(&game), Some((Mid, -2000)));
        // Só em derrota.
        assert_eq!(lost_phase(&game, true), None);
        // Empate: a mais cedo.
        let tie = [pt(0.0, 0, 0.5), pt(14.0, -1000, 0.4), pt(25.0, -2000, 0.3)];
        assert_eq!(phase(&tie), Some((Early, -1000)));
        // Partida de 20 min: não há fim de jogo; o meio vai até o último ponto.
        let short = [pt(0.0, 0, 0.5), pt(14.0, 200, 0.5), pt(20.0, -800, 0.3)];
        assert_eq!(phase(&short), Some((Mid, -1000)));
        // Sem queda de ouro em nenhuma (perdeu à frente): a fase em que a chance mais caiu, com a
        // variação de ouro dela (que não é queda).
        let ahead = [
            pt(0.0, 0, 0.5),
            pt(14.0, 1000, 0.6),
            pt(25.0, 1500, 0.45),
            pt(32.0, 3000, 0.35),
        ];
        assert_eq!(phase(&ahead), Some((Mid, 500)));
        // Nem ouro nem chance caíram: nada.
        let up = [pt(0.0, 0, 0.5), pt(14.0, 100, 0.6), pt(25.0, 200, 0.7)];
        assert_eq!(phase(&up), None);
        assert_eq!(phase(&[]), None);
    }

    #[test]
    fn close_game_stays_near_even() {
        let at = |wins: &[f64]| -> Vec<Point> {
            wins.iter()
                .enumerate()
                .map(|(i, w)| pt(i as f64, 0, *w))
                .collect()
        };
        // 3 de 5 entre 35% e 65% (os limites contam): 60%, vale.
        assert!(close(&at(&[0.35, 0.5, 0.65, 0.8, 0.9])));
        assert!(!close(&at(&[0.34, 0.5, 0.65, 0.8, 0.9])));
        // Sem a chance (fora do Rift), nunca.
        let aram: Vec<Point> = at(&[0.5; 5])
            .into_iter()
            .map(|p| Point { win: None, ..p })
            .collect();
        assert!(!close(&aram) && !close(&[]));
    }

    /// Um abate em (`x`, `y`).
    fn kill_at(
        t: i64,
        killer: i64,
        victim: i64,
        assists: &[i64],
        x: i64,
        y: i64,
    ) -> serde_json::Value {
        let mut k = kill(t, killer, victim, assists);
        k["position"] = json!({"x": x, "y": y});
        k
    }

    fn monster_at(t: i64, killer: i64, kind: &str, x: i64, y: i64) -> serde_json::Value {
        let mut m = monster(t, killer, kind);
        m["position"] = json!({"x": x, "y": y});
        m
    }

    #[test]
    fn fights_chain_deaths_close_in_time_and_place() {
        let g = Game::parse(
            &details(),
            Some(&timeline(vec![
                // Uma luta: cada morte a até 15 s e 3.000 u da anterior (a última a 20 s da primeira).
                kill_at(600_000, 8, 3, &[], 10_000, 10_000),
                kill_at(610_000, 3, 8, &[], 11_000, 10_000),
                kill_at(620_000, 9, 4, &[], 12_500, 10_000),
                // Duas mortes só: não é luta.
                kill_at(900_000, 8, 3, &[], 5000, 5000),
                kill_at(905_000, 3, 8, &[], 5000, 5000),
                // Longe da luta de antes no mapa: outra.
                kill_at(1_200_000, 8, 3, &[], 2000, 2000),
                kill_at(1_201_000, 8, 4, &[], 2000, 2000),
                kill_at(1_202_000, 3, 9, &[], 2000, 2000),
                kill_at(1_203_000, 9, 5, &[], 12_000, 12_000),
            ])),
        )
        .unwrap();
        assert_eq!(fights(&g), [vec![0, 1, 2], vec![5, 6, 7]]);
    }

    #[test]
    fn objectives_the_enemy_took_without_you() {
        let g = Game::parse(
            &details(),
            Some(&timeline(vec![
                // Você morre aos 10:00 (nível 6: 16 s); o dragão vai aos 10:05, com você morto.
                kill(600_000, 7, 2, &[]),
                monster_at(605_000, 7, "DRAGON", 9866, 4414),
                // Vivo, em (2.000, 7.000): o dragão longe (8.280 u) conta; o barão a 4.592 u, não.
                monster_at(1_300_000, 7, "DRAGON", 9866, 4414),
                monster_at(1_500_000, 7, "BARON_NASHOR", 5007, 10_471),
                // Do seu time, ou sem posição com você vivo: não.
                monster_at(1_600_000, 3, "DRAGON", 9866, 4414),
                monster(1_700_000, 8, "RIFTHERALD"),
                // Um ninho de larvas (uma morte por larva, longe de você) conta uma vez só.
                monster_at(1_800_000, 7, "HORDE", 12_000, 12_000),
                monster_at(1_810_000, 7, "HORDE", 12_000, 12_000),
                monster_at(1_820_000, 7, "HORDE", 12_000, 12_000),
            ])),
        )
        .unwrap();
        let m = missed(&g, 1);
        let got: Vec<_> = m.iter().map(|x| (x.t, x.objective, x.dead)).collect();
        assert_eq!(
            got,
            [
                (605_000, Some(Objective::Dragon), true),
                (1_300_000, Some(Objective::Dragon), false),
                (1_800_000, Some(Objective::Grubs), false),
            ]
        );
        assert_eq!(m[0].distance, 0);
        assert_eq!(m[1].distance, 8280);
        assert!(m.iter().all(|x| x.kind == MissedKind::Objective));
        // Renascido (16 s depois), já não está morto.
        assert!(dead_at(&g, 1, 615_999) && !dead_at(&g, 1, 616_000));
    }

    #[test]
    fn fights_of_your_team_without_you() {
        let fight = |t: i64, x: i64, y: i64, assist: &[i64]| {
            vec![
                kill_at(t, 8, 3, &[], x, y),
                kill_at(t + 3000, 3, 8, assist, x, y),
                kill_at(t + 6000, 9, 4, &[], x, y),
            ]
        };
        let mut events = Vec::new();
        // Longe de você (em 2.000, 7.000): sem você.
        events.extend(fight(1_200_000, 10_000, 10_000, &[]));
        // Você ajudou num abate: estava nela.
        events.extend(fight(1_500_000, 10_000, 10_000, &[2]));
        // A 2.059 u de você: perto, não conta.
        events.extend(fight(1_700_000, 3800, 8000, &[]));
        // Você morto na primeira morte dela: não conta como "sem você".
        events.push(kill(1_799_000, 7, 2, &[]));
        events.extend(fight(1_800_000, 10_000, 10_000, &[]));
        let g = Game::parse(&details(), Some(&timeline(events))).unwrap();
        let m = missed(&g, 1);
        assert_eq!(m.len(), 1, "{m:?}");
        assert_eq!(
            (m[0].t, m[0].kind, m[0].objective, m[0].dead, m[0].distance),
            (1_200_000, MissedKind::Fight, None, false, 8544)
        );
    }

    #[test]
    fn replay_moments_do_not_repeat() {
        use MomentKind::*;
        let list = moments_to_watch(&[
            (Some(600_000), FirstDeath),
            (Some(620_000), FirstObjectiveLost),
            (Some(400_000), CostliestFight),
        ]);
        // O objetivo a 20 s da primeira morte é o mesmo momento: fica a morte. Em ordem de tempo.
        let got: Vec<_> = list.iter().map(|m| (m.t, m.kind)).collect();
        assert_eq!(got, [(400_000, CostliestFight), (600_000, FirstDeath)]);
        assert!(moments_to_watch(&[(None, FirstDeath)]).is_empty());
        // Numa partida: a primeira morte, o primeiro objetivo do inimigo e a luta que tirou chance
        // (três aliados mortos e o dragão do inimigo logo depois).
        let mut events = vec![
            kill(300_000, 7, 2, &[]),
            monster(800_000, 8, "RIFTHERALD"),
            kill_at(1_200_000, 8, 3, &[], 10_000, 10_000),
            kill_at(1_203_000, 8, 4, &[], 10_000, 10_000),
            kill_at(1_206_000, 9, 5, &[], 10_000, 10_000),
            monster_at(1_212_000, 7, "DRAGON", 9866, 4414),
        ];
        let g = Game::parse(&details(), Some(&timeline(events.clone()))).unwrap();
        let got: Vec<_> = replay(&g, 1).iter().map(|m| (m.t, m.kind)).collect();
        assert_eq!(
            got,
            [
                (300_000, FirstDeath),
                (800_000, FirstObjectiveLost),
                (1_200_000, CostliestFight),
            ]
        );
        // Uma luta em que o seu time ganhou não é "a que mais custou".
        events.truncate(2);
        events.extend([
            kill_at(1_200_000, 3, 8, &[], 10_000, 10_000),
            kill_at(1_203_000, 3, 9, &[], 10_000, 10_000),
            kill_at(1_206_000, 4, 10, &[], 10_000, 10_000),
            monster_at(1_212_000, 3, "DRAGON", 9866, 4414),
        ]);
        let g = Game::parse(&details(), Some(&timeline(events))).unwrap();
        assert!(replay(&g, 1).iter().all(|m| m.kind != CostliestFight));
    }

    #[test]
    fn every_rule_the_review_can_give_is_known() {
        for id in DEATH_TIPS
            .iter()
            .copied()
            .chain(DeathTag::ALL.map(DeathTag::id))
            .chain(HABIT_RULES.map(|(id, _)| id))
            .chain([
                "cs",
                "damage",
                "kp",
                "vision",
                "thrown",
                "farmDrop",
                "controlWards",
            ])
        {
            assert_eq!(rule_id(id), Some(id), "{id}");
        }
        assert_eq!(rule_id("nada"), None);
    }

    #[test]
    fn phase_three_reaches_the_window_with_the_contract_names() {
        let mut lost = details();
        for p in lost["participants"].as_array_mut().unwrap() {
            let blue = p["teamId"] == 100;
            p["stats"]["win"] = json!(!blue);
        }
        let events = vec![
            kill(600_000, 7, 2, &[]),
            monster_at(605_000, 7, "DRAGON", 9866, 4414),
        ];
        let mut g = Game::parse(&lost, Some(&timeline(events))).unwrap();
        // O azul ganha 300 de ouro por minuto e o vermelho 400: 500 a menos por minuto no time.
        for f in &mut g.frames {
            for s in &mut f.spots[..5] {
                s.gold = 500 + f.t / 60_000 * 300;
            }
        }
        let mut r = review(&g, 1, &Line::from_game(&g, 1), None, None);
        r.rule = Some(crate::history::RuleCheck {
            rule: "greedy",
            kept: true,
            games: 3,
            kept_games: 2,
        });
        let v = serde_json::to_value(&r).unwrap();
        // 14 min × 500: a fase de rotas é a que mais perdeu ouro.
        assert_eq!(v["lostPhase"], json!({"phase": "early", "gold": -7000}));
        assert_eq!(
            v["missed"][0],
            json!({"t": 605_000, "kind": "objective", "objective": "dragon", "dead": true, "distance": 0})
        );
        assert_eq!(v["replay"][0], json!({"t": 600_000, "kind": "firstDeath"}));
        assert!(v["close"].is_boolean());
        assert_eq!(
            v["rule"],
            json!({"rule": "greedy", "kept": true, "games": 3, "keptGames": 2})
        );
        for (p, name) in GamePhase::ALL.into_iter().zip(["early", "mid", "late"]) {
            assert_eq!(serde_json::to_value(p).unwrap(), json!(name));
        }
        assert_eq!(
            serde_json::to_value(MomentKind::FirstObjectiveLost).unwrap(),
            json!("firstObjectiveLost")
        );
        assert_eq!(
            serde_json::to_value(MomentKind::CostliestFight).unwrap(),
            json!("costliestFight")
        );
        // Vitória: sem a fase; fora do Rift, nada disso.
        let won = Game::parse(&details(), Some(&timeline(vec![]))).unwrap();
        assert!(
            review(&won, 1, &Line::default(), None, None)
                .lost_phase
                .is_none()
        );
        let mut d = details();
        d["mapId"] = json!(12);
        let aram = Game::parse(&d, Some(&timeline(vec![kill(300_000, 7, 2, &[])]))).unwrap();
        let r = review(&aram, 1, &Line::default(), None, None);
        assert!(r.missed.is_empty() && r.replay.is_empty() && !r.close && r.lost_phase.is_none());
    }
}
