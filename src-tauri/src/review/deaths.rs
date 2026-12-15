//! As suas mortes: o tipo, as causas (`DeathTag`) e o custo de cada uma (ouro e chance de vitória).

use super::*;

// ----- O custo de cada morte (estimado: a timeline do cliente não traz o ouro dos eventos) -----

/// Outro abate até este tempo (ms) e distância de uma morte = briga, não uma pega.
pub(super) const FIGHT_TIME: i64 = 15_000;
pub(super) const FIGHT_NEAR: f64 = 3000.0;
/// Torre sua que cai até `AFTER_DEATH` depois de uma morte e até esta distância dela.
const TOWER_NEAR: f64 = 4500.0;
/// Fim da fase de rotas: antes, dois ou mais inimigos sem briga em volta é emboscada; depois, pega.
pub(super) const LANING: i64 = 14 * 60_000;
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
pub(super) const COSTLY: f64 = 0.03;
/// Um ponto de custo vale `CHANCE_WEIGHT` × a chance perdida na hora de escolher o que mostrar
/// (5% ≈ o peso de uma métrica bem abaixo da comparação).
pub(super) const CHANCE_WEIGHT: f64 = 8.0;

/// Valor de um abate (regra desde o 14.21, sem sequências): 300 até o nível 6 e 10 a mais por nível
/// depois; +100 no primeiro da partida; com assistência, mais a metade (dividida entre quem ajudou).
/// Sem o acúmulo pelo ouro ganho, que a timeline do cliente não traz.
pub(super) fn bounty(level: i64, first: bool, assisted: bool) -> i64 {
    let base = 300 + 10 * (level - 6).clamp(0, 12);
    base + if first { 100 } else { 0 } + if assisted { base / 2 } else { 0 }
}

/// Tempo morto (s) no nível `level` aos `t` ms (wiki, 2026-12: o acréscimo começa aos 15 min, sobe a
/// cada meio minuto e para em 50%).
pub(super) fn death_timer(level: i64, t: i64) -> f64 {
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

/// Quando renasce (ms) quem morreu aos `t` ms no nível `level`.
pub(crate) fn respawn_at(t: i64, level: i64) -> i64 {
    t + (death_timer(level, t) * 1000.0).round() as i64
}

/// Ouro médio de uma tropa aos `t` ms (a onda com a bala de canhão a cada 3 ondas, depois a cada 2 e,
/// dos 25 min em diante, em todas; wiki, 2026-12).
pub(super) fn minion_gold(t: i64) -> f64 {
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
pub(super) fn behind(me: &Spot, killer: &Spot) -> bool {
    killer.level >= me.level + BEHIND_LEVELS || killer.gold >= me.gold + BEHIND_GOLD
}

/// `beforeObjective`: o inimigo do time `team` pegou um monstro épico até 90 s depois de `t`, e a
/// morte (em `x`, `y`) não foi na briga dele: longe do objetivo ou 30 s ou mais antes. Objetivo sem
/// posição (0, 0) vale só pelo tempo.
pub(super) fn before_objective(
    t: i64,
    x: f64,
    y: f64,
    team: i64,
    objectives: &[crate::game::Taken],
) -> bool {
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
pub(super) fn revenge(prev: &Death, d: &Death) -> bool {
    let back = respawn_at(prev.t, prev.level);
    let soon = d.t > prev.t && d.t - back < REVENGE_TIME && d.kind != DeathKind::Teamfight;
    let same_place = (d.x - prev.x).hypot(d.y - prev.y) <= REVENGE_NEAR;
    let same_foe = d.killers.iter().any(|c| prev.killers.contains(c));
    soon && (same_place || same_foe)
}

/// `firstInFight`: numa briga (escaramuça ou luta de time), ninguém (de nenhum time) tinha morrido
/// nela antes: você abriu a briga morrendo (`earlier` = mortes em volta antes desta). Contar só as
/// do seu time marcava também quem morre depois de o inimigo já ter perdido alguém (43% das mortes
/// do usuário na calibração de 2026-12-10).
pub(super) fn first_in_fight(kind: DeathKind, earlier: usize) -> bool {
    matches!(kind, DeathKind::Skirmish | DeathKind::Teamfight) && earlier == 0
}

/// `overextended`: morte por campeões, sem aliado por perto, no lado inimigo do mapa do ponto de
/// vista do time `team`: selva ou base inimiga, ou além do rio na diagonal (espelhada no vermelho).
pub(super) fn overextended(kind: DeathKind, allies: usize, x: f64, y: f64, team: i64) -> bool {
    let (sx, sy) = own_side(team, x, y);
    let enemy_side = matches!(zone(x, y, team), Zone::EnemyJungle | Zone::EnemyBase)
        || sx + sy > MAP + ENEMY_SIDE_MARGIN;
    allies == 0 && kind != DeathKind::Executed && enemy_side
}

/// `greedy`: 1.300 ou mais de ouro no bolso (sem o dado, nunca).
pub(super) fn greedy(gold: Option<i64>) -> bool {
    gold.is_some_and(|g| g >= GREEDY_GOLD)
}

/// O ouro no bolso do jogador `i` no último quadro até `t`, se ele é de até 60 s antes.
pub(super) fn pocket(g: &Game, i: usize, t: i64) -> Option<i64> {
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

pub(crate) fn deaths(g: &Game, me: usize) -> Vec<Death> {
    let team = g.players[me].team;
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
            let kind = kind_of(g, k, involved.len());
            let level = g.level_before(me, k.t);
            let gold = pocket(g, me, k.t);
            let (loss, lost, chance) = loss_of(g, me, k, !involved.is_empty(), level);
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
                lost,
                chance,
                loss,
                tags: tags_of(g, me, k, kind, allies, involved.first().copied(), gold),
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

/// O abate `o` foi a até `d` (unidades do mapa) de `(x, y)`.
fn near(o: &Kill, x: f64, y: f64, d: f64) -> bool {
    (o.x - x).hypot(o.y - y) <= d
}

/// O tipo da morte `k`, por quantos inimigos participaram (`involved`) e pelas mortes em volta.
fn kind_of(g: &Game, k: &Kill, involved: usize) -> DeathKind {
    let around = g
        .kills
        .iter()
        .filter(|o| !std::ptr::eq(*o, k) && (o.t - k.t).abs() <= FIGHT_TIME)
        .filter(|o| near(o, k.x, k.y, FIGHT_NEAR))
        .count();
    match involved {
        0 => DeathKind::Executed,
        n if around + 1 >= 4 || (n >= 3 && around > 0) => DeathKind::Teamfight,
        _ if around > 0 => DeathKind::Skirmish,
        1 => DeathKind::Solo,
        _ if k.t < LANING => DeathKind::Ganked,
        _ => DeathKind::Caught,
    }
}

/// O que a morte `k` (no nível `level`; `by_champions` = algum inimigo participou) entregou ou fez
/// perder, o monstro épico que o inimigo pegou logo depois e quanto ela mexeu na chance de vitória.
fn loss_of(
    g: &Game,
    me: usize,
    k: &Kill,
    by_champions: bool,
    level: i64,
) -> (Loss, Option<Objective>, f64) {
    let team = g.players[me].team;
    let first = g.kills.first().map(|k| k.t);
    let value = |k: &Kill| {
        let level = g.spot_before(k.victim, k.t).map_or(1, |s| s.level);
        bounty(level, Some(k.t) == first, !k.assists.is_empty())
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
    let (fx, fy) = fountain(team);
    let away = death_timer(level, k.t) + ((k.x - fx).hypot(k.y - fy) / WALK).min(MAX_WALK);
    let cs = cs_rate(g, me, k.t) * away / 60.0;
    let mut loss = Loss {
        kill: if by_champions { value(k) } else { 0 },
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
    let at = (k.t + AFTER_DEATH).min(g.end_ms()).max(k.t);
    let chance = winprob::cost(g, team, at, &shift);
    (loss, lost.map(|o| o.kind), chance)
}

/// As causas da morte `k` que não dependem das outras mortes suas (`revenge` fica para `deaths`):
/// `killer` = o primeiro inimigo que participou; `gold` = o ouro no bolso.
fn tags_of(
    g: &Game,
    me: usize,
    k: &Kill,
    kind: DeathKind,
    allies: usize,
    killer: Option<usize>,
    gold: Option<i64>,
) -> Vec<DeathTag> {
    let team = g.players[me].team;
    // Mortes (dos dois times) na mesma briga, antes desta.
    let earlier = g
        .kills
        .iter()
        .filter(|o| o.t < k.t && k.t - o.t <= FIGHT_TIME)
        .filter(|o| near(o, k.x, k.y, FIGHT_NEAR))
        .count();
    let killer = killer.and_then(|i| g.spot_before(i, k.t));
    [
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
    .collect()
}
