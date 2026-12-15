//! O quadro que a janela do overlay desenha (`Frame`, em pixels físicos da área do jogo) e as contas
//! dele: CS, oponente, estatísticas, berloque, ouro em itens por rota e o gráfico.

use super::map::{OBJECTIVE_WARN, inhib_timers, objective_timers};
use super::me::Me;
use super::skills::next_skill;
use super::{ARAM_MAP, RIFT_GAME_MODE, RIFT_MAP};
use crate::assets::Assets;
use crate::enemy_spells;
use crate::fit::Profile;
use crate::hud::{self, HudConfig, Rect};
use crate::live::{Game, Player, Team};
use crate::mayhem::Cards;
use crate::mode::MAYHEM_GAME_MODE;
use crate::scout;
use crate::settings::OverlaySettings;
use crate::shop::{NextItem, items_value, next_item};
use crate::versus;
use crate::waves;
use serde::Serialize;
use std::sync::Arc;

/// Sem berloque depois de 1:30 de jogo: aviso.
const TRINKET_GRACE: f64 = 90.0;
/// Um ponto do gráfico a cada 10 s de jogo.
const GRAPH_STEP: f64 = 10.0;
const POSITIONS: [&str; 5] = ["TOP", "JUNGLE", "MIDDLE", "BOTTOM", "UTILITY"];

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct InhibTimer {
    pub x: f64,
    pub y: f64,
    /// Segundos até voltar.
    pub seconds: f64,
    /// Inibidor do seu time.
    pub ally: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Cs {
    pub total: u32,
    pub per_min: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LaneDiff {
    /// Centro entre as duas colunas do placar, na altura da linha.
    pub x: f64,
    pub y: f64,
    /// Diferença (sempre positiva).
    pub gold: u32,
    /// O seu lado (coluna da esquerda) está na frente.
    pub ally_ahead: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct NextSkill {
    /// "Q", "W", "E" ou "R".
    pub key: String,
    /// Prioridade do build para maximizar as básicas ("Q", "E", "W").
    pub order: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ObjectiveTimer {
    /// "dragon", "elder", "dragonOrElder" (não dá para saber se um time já tem a alma), "baron";
    /// "grubs" e "herald" (nascimento, `waves::spawns`); "cannon" (próxima onda com canhão).
    pub kind: String,
    /// Segundos até voltar.
    pub seconds: f64,
    /// Último minuto.
    pub soon: bool,
}

/// Você menos o inimigo da sua posição (o que o placar mostra).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Opponent {
    /// Alias do campeão inimigo (para o ícone).
    pub alias: String,
    pub cs: i64,
    pub level: i64,
    /// Ouro em itens.
    pub gold: i64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub kills: u32,
    pub deaths: u32,
    pub assists: u32,
    /// (abates + assistências) / mortes (mortes 0 contam como 1).
    pub kda: f64,
    /// Participação em abates (0..1); `None` enquanto o seu time não matou ninguém.
    pub kill_share: Option<f64>,
    /// Placar de visão por minuto.
    pub vision_per_min: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Graph {
    /// Sempre do mesmo tamanho (embaixo do placar).
    pub rect: Rect,
    /// `(segundos, seu time − inimigo)` em ouro de itens.
    pub points: Vec<(f64, f64)>,
}

/// Tudo o que a janela desenha, em pixels físicos da área de desenho do jogo.
#[derive(Debug, Clone, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Frame {
    /// Dados de exemplo (modo de ajuste sem partida).
    pub preview: bool,
    pub edit: bool,
    pub visible: bool,
    pub tab: bool,
    pub width: f64,
    pub height: f64,
    /// Escala do HUD (para o tamanho das janelinhas acompanhar o do jogo).
    pub scale: f64,
    pub game_time: f64,
    pub minimap: Option<Rect>,
    pub scoreboard: Option<Rect>,
    pub inhibitors: Vec<InhibTimer>,
    pub next_item: Option<NextItem>,
    /// Próxima habilidade a subir (com ponto sobrando).
    pub next_skill: Option<NextSkill>,
    /// Volta do dragão e do Barão depois de abatidos, nascimento das Vastilarvas e do Arauto e a
    /// próxima onda com canhão (cada um com a sua opção).
    pub objectives: Vec<ObjectiveTimer>,
    /// Itens contra a composição inimiga (`counter.rs`).
    pub counters: Vec<crate::counter::Counter>,
    pub cs: Option<Cs>,
    /// Você contra o inimigo da sua posição.
    pub opponent: Option<Opponent>,
    /// Seus KDA, participação em abates e visão por minuto.
    pub stats: Option<Stats>,
    /// Você está sem berloque.
    pub no_trinket: bool,
    /// Você contra a média de outro elo, agora.
    pub versus: Option<versus::View>,
    pub lanes: Vec<LaneDiff>,
    pub graph: Option<Graph>,
    /// Cartas do ARAM: Desordem (a janela mostra com a tecla do placar).
    pub cards: Option<Arc<Cards>>,
    /// Feitiços inimigos que você marcou.
    pub spells: Vec<enemy_spells::View>,
    /// Scout dos dois times (a janela mostra no carregamento e com a tecla do placar).
    pub scout: Option<scout::View>,
    /// Tela de carregamento: a API da partida ainda não responde.
    pub loading: bool,
    /// Meta do foco agora e o aviso da vez (`progress.rs`; só números seus).
    pub goal: Option<crate::progress::LiveGoal>,
    pub toast: Option<crate::progress::LiveToast>,
    pub settings: OverlaySettings,
}

/// Você contra o inimigo da sua posição (só quando a API dá as posições).
pub fn opponent(game: &Game, me: &Player, assets: &Assets) -> Option<Opponent> {
    if me.position.is_empty() || me.position == "NONE" {
        return None;
    }
    let e = game
        .players
        .iter()
        .find(|p| p.team != me.team && p.position == me.position)?;
    Some(Opponent {
        alias: e.alias.clone(),
        cs: i64::from(me.cs) - i64::from(e.cs),
        level: i64::from(me.level) - i64::from(e.level),
        gold: i64::from(items_value(&me.items, assets)) - i64::from(items_value(&e.items, assets)),
    })
}

/// KDA, participação em abates e visão por minuto (só os seus números e o placar do seu time).
pub fn stats(game: &Game, me: &Player) -> Stats {
    let team_kills: u32 = game
        .players
        .iter()
        .filter(|p| p.team == me.team)
        .map(|p| p.kills)
        .sum();
    let ka = f64::from(me.kills + me.assists);
    Stats {
        kills: me.kills,
        deaths: me.deaths,
        assists: me.assists,
        kda: ka / f64::from(me.deaths.max(1)),
        kill_share: (team_kills > 0).then(|| (ka / f64::from(team_kills)).min(1.0)),
        vision_per_min: if game.time >= 60.0 {
            me.ward_score / (game.time / 60.0)
        } else {
            0.0
        },
    }
}

/// Sem berloque depois do começo da partida (no Summoner's Rift).
pub fn missing_trinket(game: &Game, me: &Player, assets: &Assets) -> bool {
    game.map == RIFT_MAP
        && game.time >= TRINKET_GRACE
        && !me
            .items
            .iter()
            .any(|(id, _)| assets.item_has(*id, "Trinket"))
}

/// Ordem das linhas do placar: por posição quando todos têm uma diferente (ranqueada), senão a
/// da API.
fn rows(mut v: Vec<&Player>) -> Vec<&Player> {
    let idx = |p: &&Player| POSITIONS.iter().position(|x| *x == p.position);
    let mut seen = 0u8;
    let distinct = v.iter().all(|p| {
        idx(p).is_some_and(|i| {
            let bit = 1u8 << i;
            let new = seen & bit == 0;
            seen |= bit;
            new
        })
    });
    if distinct {
        v.sort_by_key(idx);
    }
    v
}

/// Seu time e o inimigo, por linha do placar (aliados à esquerda).
pub(super) fn teams(game: &Game, my_team: Team) -> (Vec<&Player>, Vec<&Player>) {
    let (allies, enemies): (Vec<&Player>, _) = game.players.iter().partition(|p| p.team == my_team);
    (rows(allies), rows(enemies))
}

/// Diferença de ouro em itens de cada par de rotas, no meio do placar.
pub fn lane_diffs(game: &Game, my_team: Team, assets: &Assets, w: f64, h: f64) -> Vec<LaneDiff> {
    let (allies, enemies) = teams(game, my_team);
    allies
        .iter()
        .zip(&enemies)
        .take(5)
        .enumerate()
        .filter_map(|(row, (a, e))| {
            let diff =
                i64::from(items_value(&a.items, assets)) - i64::from(items_value(&e.items, assets));
            if diff == 0 {
                return None;
            }
            let (x, y) = hud::scoreboard_row_center(row, w, h);
            Some(LaneDiff {
                x,
                y,
                gold: u32::try_from(diff.unsigned_abs()).unwrap_or(u32::MAX),
                ally_ahead: diff > 0,
            })
        })
        .collect()
}

/// Ouro em itens do seu time menos o do inimigo.
pub fn team_diff(game: &Game, my_team: Team, assets: &Assets) -> f64 {
    let (allies, enemies) = teams(game, my_team);
    let sum = |v: &[&Player]| -> f64 {
        v.iter()
            .map(|p| f64::from(items_value(&p.items, assets)))
            .sum()
    };
    sum(&allies) - sum(&enemies)
}

/// Pontos do gráfico (um a cada 10 s de jogo, desde que o app viu a partida).
#[derive(Debug, Default, Clone)]
pub struct GoldHistory {
    points: Vec<(f64, f64)>,
}

impl GoldHistory {
    pub fn push(&mut self, time: f64, diff: f64) {
        // Partida nova (ou o tempo voltou): começa de novo.
        if self.points.last().is_some_and(|(t, _)| time + 1.0 < *t) {
            self.points.clear();
        }
        match self.points.last() {
            Some((t, _)) if time - t < GRAPH_STEP => {}
            _ => self.points.push((time, diff)),
        }
    }
    /// Os pontos guardados mais o de agora.
    pub fn with_now(&self, time: f64, diff: f64) -> Vec<(f64, f64)> {
        let mut v = self.points.clone();
        if v.last().is_none_or(|(t, _)| time > *t) {
            v.push((time, diff));
        }
        v
    }
    pub fn clear(&mut self) {
        self.points.clear();
    }
}

/// Gráfico embaixo do placar, sempre do mesmo tamanho para a resolução.
pub fn graph_rect(w: f64, h: f64) -> Rect {
    let sb = hud::scoreboard(w, h);
    let k = hud::ui_scale(w, h);
    let (gw, gh) = (620.0 * k, 150.0 * k);
    Rect {
        x: sb.x + (sb.w - gw) / 2.0,
        y: sb.y + sb.h + 10.0 * k,
        w: gw,
        h: gh,
    }
}

pub struct Inputs<'a> {
    pub game: &'a Game,
    pub me: &'a Me,
    pub assets: Option<&'a Assets>,
    pub hud: HudConfig,
    pub settings: &'a OverlaySettings,
    pub w: f64,
    pub h: f64,
}

/// Monta o quadro da janela. `history` recebe o ponto de agora.
pub fn build_frame(i: &Inputs, history: &mut GoldHistory) -> Frame {
    let (w, h, s) = (i.w, i.h, i.settings);
    let me = i.me.find(i.game);
    let my_team = me.map_or(Team::Order, |p| p.team);
    let minimap = hud::minimap(w, h, &i.hud);
    let mut f = Frame {
        width: w,
        height: h,
        scale: hud::ui_scale(w, h),
        game_time: i.game.time,
        minimap: Some(minimap),
        scoreboard: Some(hud::scoreboard(w, h)),
        settings: s.clone(),
        ..Default::default()
    };
    // Inibidores: posições do Summoner's Rift.
    if s.inhibitors && i.game.map == 11 {
        f.inhibitors = inhib_timers(i.game, my_team, &minimap);
    }
    let aram = i.game.map == ARAM_MAP;
    // Cartas: só no Desordem, e só as do campeão que você está jogando mesmo.
    if s.cards && i.game.mode == MAYHEM_GAME_MODE {
        f.cards = me.and_then(|p| i.me.cards_of(&p.alias)).cloned();
    }
    if s.objectives && i.game.map == RIFT_MAP {
        f.objectives = objective_timers(i.game);
    }
    // Nascimentos e ondas: regras do Summoner's Rift das partidas normais (não do treino de
    // outros modos no mesmo mapa).
    let rift = i.game.map == RIFT_MAP && i.game.mode == RIFT_GAME_MODE;
    if s.spawns && rift {
        f.objectives.extend(
            waves::spawns(i.game.time)
                .into_iter()
                .map(|(kind, seconds)| ObjectiveTimer {
                    kind: kind.into(),
                    seconds,
                    soon: seconds <= OBJECTIVE_WARN,
                }),
        );
    }
    if s.waves
        && rift
        && let Some((seconds, _)) = waves::next_cannon(i.game.time, waves::first_wave(i.game))
    {
        f.objectives.push(ObjectiveTimer {
            kind: "cannon".into(),
            seconds,
            soon: false,
        });
    }
    if s.skill_order
        && me.is_some()
        && let (Some(ranks), Some(level)) = (i.game.abilities, i.game.level)
    {
        f.next_skill = next_skill(&i.me.skills, ranks, level);
    }
    if s.stats
        && let Some(p) = me
    {
        f.stats = Some(stats(i.game, p));
    }
    // No ARAM não há rotas: CS por minuto e diferença por rota não dizem nada.
    if s.cs_per_min
        && !aram
        && let Some(p) = me
        && i.game.time >= 60.0
    {
        f.cs = Some(Cs {
            total: p.cs,
            per_min: f64::from(p.cs) / (i.game.time / 60.0),
        });
    }
    if let Some(assets) = i.assets {
        if s.next_item
            && let Some(p) = me
        {
            f.next_item = next_item(i.me.active_path(p, assets), p, i.game.gold, assets);
        }
        if s.opponent
            && !aram
            && let Some(p) = me
        {
            f.opponent = opponent(i.game, p, assets);
        }
        // Rift e ARAM (na Arena os itens são outros).
        if s.counter_items
            && (i.game.map == RIFT_MAP || aram)
            && let Some(p) = me
        {
            let style = Profile::of_game(
                &p.items.iter().map(|(id, _)| *id).collect::<Vec<_>>(),
                i.me.plan(assets),
                assets,
            )
            .and_then(|pr| pr.style());
            f.counters = crate::counter::counters(i.game, p, style, assets);
        }
        if s.trinket
            && let Some(p) = me
        {
            f.no_trinket = missing_trinket(i.game, p, assets);
        }
        if s.gold_diff && !aram && me.is_some() {
            f.lanes = lane_diffs(i.game, my_team, assets, w, h);
        }
        if me.is_some() {
            let diff = team_diff(i.game, my_team, assets);
            history.push(i.game.time, diff);
            if s.gold_graph {
                f.graph = Some(Graph {
                    rect: graph_rect(w, h),
                    points: history.with_now(i.game.time, diff),
                });
            }
        }
    }
    f
}
